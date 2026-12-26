//! What a weapon looks like once it has left the hand.
//!
//! `combat` and `arsenal` fly bare bodies about: a `Projectile`, a `Disc`, a `Drone`, each no more
//! than a place and a heading. Here they get dressed (`dress`): the thing itself where the thing
//! is thrown, and a bolt or a rivet or a rocket where something comes out of a barrel. What
//! streams behind them (`follow`), and everything that is only light (`swing`, `beams`,
//! `fields`), is strokes in `bits`.
//!
//! A shot leaves from the end of the weapon that fired it, wherever Milo or the arms round his
//! head have it pointed; the simulation's own path, which starts in the middle of him, takes over
//! within a few metres.
//!
//! Presentation only: every machine with a picture runs it, headless never does.

use crate::armory::{self, Arced, Model};
use crate::arsenal::{BellMark, Disc, EvolvePop, Meatball, Repulsor, Wisp, YoYoBody};
use crate::echo::Echo;
use crate::bits::{lin, Band, Bit, Bits, Shape, CREAM, GOLD, SMOKE, WHITE_HOT};
use crate::combat::{Beam, Drone, Projectile};
use crate::config::*;
use crate::content::weapons::{Behavior, WeaponKind};
use crate::enemies::{Enemy, EnemyProjectile, MortarShell};
use crate::meshkit::{at, mix, tone, MeshData};
use crate::milo::{self, Milo};
use crate::planet::CurrentPlanet;
use crate::player::Player;
use crate::run::PlayerState;
use crate::sphere;
use crate::suits::{CREAM as PAINT, GOLD as GILT, RUBBER, STEEL};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use rand::Rng;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How a weapon's shots are drawn in flight.
struct Look {
    /// The model's size, the axis it turns about in its own frame, and how fast (rad/s).
    size: f32,
    axis: Vec3,
    rate: f32,
    /// Where on the model its ribbons begin; how wide, how long (metres) and how solid they are.
    tips: &'static [Vec3],
    width: f32,
    length: f32,
    alpha: f32,
}

const MIDDLE: &[Vec3] = &[Vec3::ZERO];
const WINGTIPS: &[Vec3] = &[Vec3::new(-0.42, 0.0, 0.12), Vec3::new(0.42, 0.0, 0.12)];
const BOTH_ENDS: &[Vec3] = &[Vec3::new(0.0, 0.0, -0.52), Vec3::new(0.0, 0.0, 0.46)];

fn look(kind: WeaponKind) -> Look {
    use WeaponKind::*;
    let still = Look { size: 1.0, axis: Vec3::Y, rate: 0.0, tips: MIDDLE, width: 0.2, length: 2.0, alpha: 0.8 };
    match kind {
        LaserPistol => Look { width: 0.24, length: 2.6, ..still },
        GatlingLaser => Look { size: 0.82, width: 0.17, length: 2.2, ..still },
        RivetGun => Look { size: 1.25, axis: Vec3::Z, rate: 26.0, width: 0.13, length: 1.5, alpha: 0.7, ..still },
        Riveter9000 => Look { size: 1.45, axis: Vec3::Z, rate: 26.0, width: 0.18, length: 2.2, ..still },
        Kunai => Look { size: 1.5, axis: Vec3::Z, rate: 9.0, width: 0.15, length: 2.6, alpha: 0.7, ..still },
        BladeStorm => Look { size: 1.75, axis: Vec3::Z, rate: 13.0, width: 0.24, length: 3.8, alpha: 0.9, ..still },
        // (they leave the hand on one world only: `worlds::pebble::round`)
        Wrench => Look { size: 1.7, rate: 17.0, tips: BOTH_ENDS, width: 0.26, length: 2.8, alpha: 0.85, ..still },
        MegaWrench => Look { size: 1.6, rate: 14.0, tips: BOTH_ENDS, width: 0.40, length: 4.0, alpha: 0.95, ..still },
        Boomerang => Look { size: 1.9, rate: 19.0, tips: WINGTIPS, width: 0.24, length: 2.6, alpha: 0.85, ..still },
        SatelliteArray => Look { size: 1.8, rate: 15.0, tips: WINGTIPS, width: 0.30, length: 3.6, alpha: 0.95, ..still },
        RicochetDisc => Look { size: 1.9, rate: 24.0, width: 0.66, length: 6.0, alpha: 0.50, ..still },
        Omnidisc => Look { size: 2.1, rate: 28.0, width: 0.86, length: 9.0, alpha: 0.62, ..still },
        RocketPod | MirvPod => Look { size: if kind == MirvPod { 0.95 } else { 1.25 }, axis: Vec3::Z, rate: 2.4, width: 0.26, length: 1.3, ..still },
        MeatballComet | RaguRain => Look { axis: Vec3::new(1.0, 0.0, 0.5), rate: 9.0, width: 0.62, length: 3.6, alpha: 0.65, ..still },
        YoYo | SwordYo => Look { size: 1.55, axis: Vec3::X, rate: -24.0, width: 0.22, length: 2.6, alpha: 0.7, ..still },
        Drones => Look { width: 0.12, length: 1.7, alpha: 0.7, ..still },
        DroneSwarm => Look { size: 0.86, width: 0.14, length: 2.4, ..still },
        Angelus => Look { width: 0.36, length: 2.2, alpha: 0.35, ..still },
        _ => still,
    }
}

// ------------------------------------------------------------------ the models

/// Turn a +Y model part to point along -Z, the way things fly.
fn fwd(z: f32) -> Transform {
    Transform::from_xyz(0.0, 0.0, z).with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
}

/// What `kind` sends through the air, flying toward -Z round its own middle.
pub fn craft(kind: WeaponKind) -> Model {
    use WeaponKind::*;
    let sig = kind.def().color;
    let (mut m, mut g) = (MeshData::new(), MeshData::new());
    let carried = |by: Vec3| {
        let (mut m, mut g) = (MeshData::new(), MeshData::new());
        let model = armory::model(kind);
        m.append(&model.solid, at(-by));
        g.append(&model.glow, at(-by));
        Model { solid: m, glow: g }
    };
    match kind {
        Wrench | MegaWrench => {
            // flat, and turning about its own middle
            let model = armory::model(kind);
            let tf = Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)) * at(Vec3::Y * if kind == Wrench { -0.44 } else { -0.54 });
            m.append(&model.solid, tf);
            g.append(&model.glow, tf);
        }
        LaserPistol | GatlingLaser => {
            // a drop of light, white at the point
            g.add_lathe(&[(0.0, -0.60), (0.035, -0.50), (0.070, -0.14), (0.086, 0.16), (0.073, 0.34), (0.040, 0.46), (0.0, 0.50)], 12, fwd(0.0), sig);
            let c = lin(sig);
            g.paint_since(0, |p, _, _| {
                let t = ((-p.z + 0.10) / 0.45).clamp(0.0, 1.0);
                (c * 1.3).lerp(WHITE_HOT, t * t * (3.0 - 2.0 * t))
            });
        }
        RivetGun | Riveter9000 => {
            m.add_lathe(&[(0.0, -0.22), (0.105, -0.215), (0.125, -0.17), (0.095, -0.11), (0.052, -0.10), (0.052, 0.13), (0.0, 0.13)], 14, fwd(0.0), STEEL);
            g.add_lathe(&[(0.053, 0.11), (0.050, 0.17), (0.028, 0.23), (0.0, 0.25)], 12, fwd(0.0), tone(sig, 1.9));
        }
        Kunai | BladeStorm => {
            let blade = armory::model(Kunai);
            m.append(&blade.solid, at(Vec3::new(0.0, 0.0, 0.18)));
            if kind == BladeStorm {
                for s in [-1.0, 1.0] {
                    g.add_ellipsoid(Vec3::new(0.012, 0.014, 0.17), 1, at(Vec3::new(0.045 * s, 0.0, -0.18)).with_rotation(Quat::from_rotation_y(0.22 * s)), tone(sig, 1.9));
                }
            }
        }
        RocketPod | MirvPod => {
            // it has seen its picture in a comic, and is trying to live up to it
            m.add_lathe(&[(0.0, -0.33), (0.085, -0.33), (0.120, -0.27), (0.150, -0.08), (0.152, 0.08), (0.128, 0.22), (0.078, 0.33), (0.030, 0.385), (0.0, 0.395)], 22, fwd(0.0), PAINT);
            let c = lin(sig);
            m.paint_since(0, |p, _, old| if p.z < -0.20 || (0.02..0.10).contains(&p.z) { c } else { old });
            let fin = [Vec2::new(0.0, -0.10), Vec2::new(0.13, -0.19), Vec2::new(0.15, -0.10), Vec2::new(0.02, 0.10)];
            for i in 0..4 {
                let q = Quat::from_rotation_z(i as f32 * FRAC_PI_2 + PI * 0.25);
                let tf = Transform::from_rotation(q) * Transform::from_xyz(0.12, 0.0, 0.20).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
                m.add_extrude(&fin, 0.034, 0.008, tf, tone(sig, 0.8));
            }
            m.add_lathe(&[(0.092, 0.0), (0.082, -0.055), (0.0, -0.050)], 18, fwd(0.32), RUBBER);
            for s in [-1.0, 1.0] {
                m.add_ellipsoid(Vec3::new(0.034, 0.056, 0.058), 2, at(Vec3::new(0.088 * s, 0.085, -0.17)), Color::WHITE);
                m.add_ellipsoid(Vec3::new(0.018, 0.030, 0.030), 1, at(Vec3::new(0.108 * s, 0.092, -0.197)), RUBBER);
                // a determined brow
                m.add_box(Vec3::new(0.050, 0.022, 0.115), at(Vec3::new(0.090 * s, 0.143, -0.178)).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.0, 0.42, -0.35 * s)), RUBBER);
            }
            let from = g.mark();
            g.add_lathe(&[(0.0, 0.0), (0.075, 0.01), (0.098, 0.07), (0.072, 0.20), (0.030, 0.36), (0.0, 0.46)], 14, Transform::from_xyz(0.0, 0.0, 0.33).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), sig);
            g.paint_since(from, |p, _, _| {
                let t = ((p.z - 0.36) / 0.36).clamp(0.0, 1.0);
                WHITE_HOT.lerp(GOLD * 2.0, (t * 2.0).min(1.0)).lerp(c * 1.6, (t * 2.0 - 1.0).max(0.0))
            });
        }
        Drones | DroneSwarm => {
            // one eye, two ears, no off switch
            let angry = kind == DroneSwarm;
            let shell = if angry { mix(GILT, PAINT, 0.25) } else { PAINT };
            m.add_squircle(Vec3::new(0.27, 0.235, 0.26), 2.7, 3, at(Vec3::ZERO), shell);
            m.add_squircle(Vec3::new(0.278, 0.075, 0.266), 2.7, 3, at(Vec3::Y * 0.135), sig);
            // the socket, and in it the eye
            m.add_lathe(&[(0.185, 0.0), (0.185, 0.045), (0.150, 0.055), (0.140, 0.02), (0.0, 0.015)], 24, fwd(-0.215), RUBBER);
            g.add_ellipsoid(Vec3::new(0.105, if angry { 0.075 } else { 0.105 }, 0.055), 2, at(Vec3::new(0.0, 0.0, -0.245)), tone(sig, 1.8));
            for s in [-1.0, 1.0] {
                m.add_lathe(&[(0.0, -0.05), (0.085, -0.045), (0.098, 0.0), (0.085, 0.045), (0.0, 0.05)], 16, at(Vec3::new(0.32 * s, 0.02, 0.03)).with_rotation(Quat::from_rotation_z(FRAC_PI_2)), tone(sig, 0.75));
                m.add_squircle(Vec3::new(0.030, 0.012, 0.21), 3.0, 2, at(Vec3::new(0.36 * s, 0.02, 0.03)).with_rotation(Quat::from_rotation_x(0.8 * s)), STEEL);
            }
            if angry {
                m.add_box(Vec3::new(0.30, 0.05, 0.05), at(Vec3::new(0.0, 0.105, -0.262)), RUBBER);
            }
            m.add_tube(&[Vec3::new(0.0, 0.20, 0.05), Vec3::new(0.02, 0.34, 0.09)], &[0.013, 0.009], 6, Transform::IDENTITY, STEEL);
            g.add_ellipsoid(Vec3::splat(0.034), 1, at(Vec3::new(0.02, 0.36, 0.09)), tone(sig, 1.9));
            g.add_lathe(&[(0.075, 0.0), (0.040, 0.03), (0.0, 0.04)], 14, Transform::from_xyz(0.0, 0.0, 0.245).with_rotation(Quat::from_rotation_x(FRAC_PI_2)), tone(sig, 1.4));
        }
        MeatballComet | RaguRain => {
            m.add_ellipsoid(Vec3::splat(0.50), 3, at(Vec3::ZERO), Color::srgb(0.50, 0.27, 0.17));
            m.deform_since(0, |p| p * (1.0 + 0.10 * (p.x * 17.0).sin() * (p.y * 15.0 + 1.3).sin() * (p.z * 16.0 + 2.1).sin()));
            // the sauce, over the top and down the sides
            let sauce = Vec3::new(0.62, 0.10, 0.03);
            m.paint_since(0, |p, _, old| if p.y > 0.13 + 0.15 * (p.z.atan2(p.x) * 5.0).sin() { sauce } else { old });
            for i in 0..9 {
                let (a, y) = (i as f32 * 2.399, 0.42 + 0.05 * ((i as f32 * 0.618).fract()));
                let r = (0.27 - y * y).max(0.0).sqrt() + 0.02;
                m.add_box(Vec3::new(0.075, 0.025, 0.035), at(Vec3::new(a.cos() * r, y, a.sin() * r)).with_rotation(Quat::from_euler(EulerRot::YXZ, a, 0.3, 0.2)), Color::srgb(1.0, 0.93, 0.70));
            }
            // garnish. It is a comet, not a savage.
            for s in [-1.0, 1.0] {
                m.add_ellipsoid(Vec3::new(0.15, 0.018, 0.075), 2, at(Vec3::new(0.10 * s, 0.525, 0.0)).with_rotation(Quat::from_rotation_z(0.30 * s)), Color::srgb(0.30, 0.66, 0.26));
            }
        }
        RicochetDisc => return carried(Vec3::new(0.0, 0.0, -0.188)),
        Omnidisc => return carried(Vec3::new(0.0, 0.0, -0.232)),
        YoYo | SwordYo => return carried(Vec3::new(0.0, -0.02, -0.20)),
        CosmonautsBell | Angelus => {
            // somebody's grandfather, on your side now
            let (sheet, face) = (Color::srgb(1.0, 0.95, 0.80), RUBBER);
            g.add_lathe(&[(0.0, -0.36), (0.24, -0.36), (0.37, -0.42), (0.335, -0.18), (0.305, 0.08), (0.275, 0.26), (0.18, 0.39), (0.0, 0.44)], 32, Transform::IDENTITY, tone(sheet, 0.95));
            g.deform_since(0, |p| if p.y < -0.20 { p + Vec3::Y * 0.065 * (p.z.atan2(p.x) * 5.0).sin() * ((-0.20 - p.y) / 0.2).min(1.0) } else { p });
            for s in [-1.0, 1.0] {
                m.add_ellipsoid(Vec3::new(0.040, 0.066, 0.025), 2, at(Vec3::new(0.095 * s, 0.15, -0.285)), face);
                g.add_ellipsoid(Vec3::new(0.045, 0.026, 0.015), 1, at(Vec3::new(0.170 * s, 0.065, -0.255)), Color::srgb(1.0, 0.62, 0.55));
                m.add_ellipsoid(Vec3::new(0.060, 0.10, 0.055), 2, at(Vec3::new(0.325 * s, -0.03, -0.09)).with_rotation(Quat::from_rotation_z(0.7 * s)), sheet);
            }
            let smile: Vec<Vec3> = (0..=8).map(|i| (205.0 + 130.0 * i as f32 / 8.0f32).to_radians()).map(|a| Vec3::new(a.cos() * 0.070, 0.095 + a.sin() * 0.055, -0.302)).collect();
            m.add_tube(&smile, &[0.010; 9], 6, Transform::IDENTITY, face);
            g.add_torus(0.21, 0.026, 32, 8, Transform::from_xyz(0.0, 0.60, 0.03).with_rotation(Quat::from_rotation_x(0.16)), tone(GILT, 2.0));
        }
        _ => return armory::model(kind),
    }
    Model { solid: m, glow: g }
}

// ------------------------------------------------------------------ dressing them

/// A dressed body: its model, and where it has been.
#[derive(Component)]
pub struct Wake {
    kind: WeaponKind,
    /// Whose it is (a friend's leaves a quieter trail).
    owner: Option<Entity>,
    skin: Entity,
    light: Entity,
    /// From the body to the end of the weapon that let it go.
    off: Vec3,
    /// A size of its own on top of the look's.
    size: f32,
    age: f32,
    flown: f32,
    puffed: f32,
    last: Vec3,
    lines: Vec<VecDeque<Vec3>>,
}

/// The model under a body.
#[derive(Component)]
pub struct Skin;

/// Points kept of each ribbon.
const LINE: usize = 11;

/// What is fast has arrived after two or three pictures, and nobody has seen it. So its line stays
/// in the air for this long after it, and is pulled in after the shot from behind.
const AFTERGLOW: f32 = 0.16;
/// A shot has arrived when it is this far from the middle of somebody (`combat::projectile_step`
/// asks no more than that): the rest of the way its line goes alone.
const SHORT: f32 = 1.0;

/// The line of a shot that is no more.
pub struct Glow {
    owner: Option<Entity>,
    /// The newest first, the last of them where it came from.
    pts: Vec<Vec3>,
    width: f32,
    col: Vec3,
    alpha: f32,
    /// Seconds since there was a shot at the end of it.
    age: f32,
}

fn glows_on(kind: WeaponKind) -> bool {
    use WeaponKind::*;
    matches!(kind, LaserPistol | GatlingLaser | RivetGun | Riveter9000 | Kunai | BladeStorm)
}

/// `pts` without the last `cut` (0..1) of its length.
fn pulled_in(pts: &[Vec3], cut: f32) -> Vec<Vec3> {
    let whole: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = whole * (1.0 - cut.clamp(0.0, 1.0));
    let mut out = Vec::with_capacity(pts.len());
    out.extend(pts.first());
    for w in pts.windows(2) {
        let d = w[0].distance(w[1]);
        if d >= left {
            out.push(w[0].lerp(w[1], left / d.max(1e-4)));
            break;
        }
        left -= d;
        out.push(w[1]);
    }
    out
}

type AnyBody = Or<(With<Projectile>, With<Drone>, With<Disc>, With<Meatball>, With<YoYoBody>, With<Wisp>)>;

/// Give every body that has none a model, and send it off from the right end of the right weapon.
#[allow(clippy::type_complexity)]
pub fn dress(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut bits: ResMut<Bits>,
    bare: Query<
        (Entity, &Transform, Option<&Projectile>, Option<&Drone>, Option<&Disc>, Option<&Meatball>, Option<&YoYoBody>, Option<&Wisp>),
        (AnyBody, Without<Wake>),
    >,
    rigs: Query<&Milo>,
    places: Query<&GlobalTransform>,
) {
    if bare.is_empty() {
        return;
    }
    let (paint, glow) = (milo::paint(&mut materials), milo::glow(&mut materials));
    for (e, tf, shot, drone, disc, ball, yoyo, wisp) in &bare {
        let owner = shot.map(|p| p.owner).or(drone.map(|d| d.owner)).or(disc.map(|d| d.owner)).or(ball.map(|b| b.owner)).or(yoyo.map(|y| y.owner)).or(wisp.and_then(|w| w.owner));
        let (kind, from) = match (shot, drone, disc, ball, yoyo) {
            (Some(p), ..) => (p.weapon, Some(p.owner)),
            (_, Some(d), ..) => (d.weapon, None),
            (_, _, Some(d), ..) => (d.weapon, Some(d.owner)),
            (_, _, _, Some(m), _) => (m.weapon, (m.t < 0.05).then_some(m.owner)),
            (.., Some(y)) => (y.weapon, None),
            _ => (WeaponKind::Angelus, None),
        };
        let mouth = from
            .and_then(|o| rigs.get(o).ok())
            .and_then(|m| m.arm(kind))
            .and_then(|slot| places.get(slot).ok())
            .map(|g| g.transform_point(armory::muzzle(kind)))
            .filter(|m| m.distance(tf.translation) < 2.2);
        if let (Some(m), Some(p)) = (mouth, shot) {
            bits.of(p.owner, |b| muzzle(b, kind, m));
        }
        let id = |part: &str| milo::key(part, kind.code());
        let mut model = None;
        let solid = milo::shared(&mut meshes, id("shot"), || {
            let c = craft(kind);
            model = Some(c.glow);
            c.solid.build()
        });
        let lit = milo::shared(&mut meshes, id("shot glow"), || model.take().unwrap_or_else(|| craft(kind).glow).build());
        let has = |h: &Handle<Mesh>| meshes.get(h).is_some_and(|m| m.count_vertices() > 0);
        let skin = commands.spawn((Skin, ChildOf(e), Transform::from_scale(Vec3::splat(0.001)), Visibility::default())).id();
        if has(&solid) {
            commands.entity(skin).insert((Mesh3d(solid), MeshMaterial3d(paint.clone())));
        }
        let light = commands.spawn((Skin, ChildOf(skin), NotShadowCaster, Transform::IDENTITY, Visibility::default())).id();
        if has(&lit) {
            commands.entity(light).insert((Mesh3d(lit), MeshMaterial3d(glow.clone())));
        }
        commands.entity(e).insert(Wake {
            kind,
            owner,
            skin,
            light,
            off: mouth.map_or(Vec3::ZERO, |m| m - tf.translation),
            size: ball.map_or(1.0, |m| if kind == WeaponKind::RaguRain && m.split == 0 { 0.74 } else { 1.0 }),
            age: 0.0,
            flown: 0.0,
            puffed: 0.0,
            last: tf.translation,
            // (from the end of the barrel, so there is a line in the very first picture of it)
            lines: vec![mouth.filter(|_| glows_on(kind)).into_iter().collect(); look(kind).tips.len()],
        });
    }
}

/// The flash at the end of the barrel.
fn muzzle(bits: &mut Bits, kind: WeaponKind, at: Vec3) {
    let col = lin(kind.def().color);
    match kind {
        // ten a second is a strobe, not a flash
        WeaponKind::GatlingLaser if bits.calm => {}
        // (its rays have to reach out from behind him: that is where the camera is)
        WeaponKind::LaserPistol => bits.glint(at, 0.78, 0.11, col * 2.4),
        WeaponKind::GatlingLaser => bits.glint(at, 0.42, 0.09, col * 2.4),
        WeaponKind::RivetGun | WeaponKind::Riveter9000 if !bits.calm => {
            let up = at.normalize_or(Vec3::Y);
            bits.add(Bit::new(Shape::Burst { points: 6 }, at, up, 0.26, 0.09, WHITE_HOT).to(col * 1.6).spin(rand::random::<f32>() * TAU, 0.0).filler());
        }
        WeaponKind::RocketPod | WeaponKind::MirvPod => {
            let up = at.normalize_or(Vec3::Y);
            for _ in 0..3 {
                let v = Vec3::new(rand::random::<f32>() - 0.5, rand::random::<f32>() - 0.5, rand::random::<f32>() - 0.5) * 3.0;
                bits.smoke(at, up, v, 0.30, 0.45, SMOKE, SMOKE * 0.8);
            }
        }
        _ => {}
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Turn every model, and draw what streams behind it. After `bits::step`.
#[allow(clippy::type_complexity)]
pub fn follow(
    time: Res<Time>,
    mut bits: ResMut<Bits>,
    mut bodies: Query<(Entity, &mut Wake, &Transform, Option<&YoYoBody>), Without<Skin>>,
    mut skins: Query<&mut Transform, With<Skin>>,
    owners: Query<(&Transform, &Milo), (Without<Skin>, Without<Wake>)>,
    (pay, echoes): (Query<&crate::arsenal::WeaponProcs>, Query<&Echo>),
    places: Query<&GlobalTransform>,
    mut glows: Local<bevy::ecs::entity::EntityHashMap<Glow>>,
) {
    let dt = time.delta_secs();
    let mut rng = rand::thread_rng();
    // ---- the lines of those who have arrived
    glows.retain(|e, g| {
        if bodies.contains(*e) {
            return true;
        }
        let k = g.age / AFTERGLOW;
        g.age += dt;
        if k < 1.0 && g.pts.len() >= 2 {
            bits.of(g.owner, |b| b.ribbon(pulled_in(&g.pts, k), g.width * (1.15 - 0.55 * k), g.col, g.alpha));
        }
        k < 1.0
    });
    for (e, mut w, tf, yoyo) in &mut bodies {
        let w = &mut *w;
        let l = look(w.kind);
        w.age += dt;
        let step = tf.translation - w.last;
        w.last = tf.translation;
        // (a drone's owner blinked away: that is not a trail)
        let jumped = step.length() > 6.0;
        w.flown += if jumped { 0.0 } else { step.length() };
        let off = w.off * (1.0 - smooth(0.0, 3.2, w.flown));
        let pos = tf.translation + off;
        let turn = Quat::from_axis_angle(l.axis.normalize_or(Vec3::Y), w.age * l.rate);
        let size = l.size * w.size * (0.35 + 0.65 * smooth(0.0, 0.07, w.age));
        if let Ok(mut s) = skins.get_mut(w.skin) {
            s.translation = tf.rotation.inverse() * off / tf.scale.max(Vec3::splat(1e-3));
            s.rotation = turn;
            s.scale = Vec3::splat(size);
        }

        // ---- the ribbons: a point every so many metres, so they look the same at any frame rate
        let gap = l.length / LINE as f32;
        let col = lin(w.kind.def().color) * 1.35;
        for (line, tip) in w.lines.iter_mut().zip(l.tips) {
            if jumped {
                line.clear();
            }
            let p = pos + tf.rotation * (turn * *tip) * tf.scale.x * size;
            // (a tip that whirls covers ground of its own)
            let gap = if l.tips.len() > 1 { gap.max(0.14) } else { gap };
            if line.front().is_none_or(|q| q.distance(p) >= gap) {
                line.push_front(p);
                line.truncate(LINE);
            }
            if line.len() >= 2 && l.width > 0.0 {
                // (a long way between points shows as corners, on what goes round in a ring)
                let pts: Vec<Vec3> = std::iter::once(p).chain(line.iter().skip(1).copied()).collect();
                let width = l.width * tf.scale.x.max(0.4);
                bits.of(w.owner, |b| b.ribbon(finer(&pts, if gap > 0.3 { 3 } else { 1 }), width, col, l.alpha));
                if glows_on(w.kind) {
                    let on = p + step.normalize_or_zero() * SHORT;
                    glows.insert(e, Glow { owner: w.owner, pts: std::iter::once(on).chain(pts).collect(), width, col, alpha: l.alpha, age: 0.0 });
                }
            }
        }

        let up = pos.normalize_or(Vec3::Y);
        match w.kind {
            WeaponKind::RocketPod | WeaponKind::MirvPod => {
                if let Ok(mut s) = skins.get_mut(w.light) {
                    let k = if bits.calm { 1.0 } else { rng.gen_range(0.75..1.35) };
                    // (from the nozzle, not from the middle of the rocket)
                    s.scale = Vec3::new(1.0, 1.0, k);
                    s.translation = Vec3::Z * 0.33 * (1.0 - k);
                }
                while w.flown - w.puffed > 0.62 {
                    w.puffed += 0.62;
                    let v = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0)) * 0.7;
                    let back = -(tf.rotation * Vec3::NEG_Z) * 0.55 * l.size;
                    bits.smoke(pos + back, up, v, rng.gen_range(0.17..0.27) * l.size, rng.gen_range(0.42..0.62), SMOKE, SMOKE * 0.8);
                }
            }
            WeaponKind::MeatballComet | WeaponKind::RaguRain => {
                while w.flown - w.puffed > 1.3 {
                    w.puffed += 1.3;
                    bits.chip(pos, up, step / dt.max(1e-3) * 0.35, 0.09 * tf.scale.x, crate::bits::TOMATO);
                    bits.smoke(pos + up * 0.3, up, up * 0.6, 0.20 * tf.scale.x, 0.4, SMOKE, SMOKE * 0.86);
                }
            }
            WeaponKind::Omnidisc | WeaponKind::SatelliteArray => {
                while w.flown - w.puffed > 1.8 {
                    w.puffed += 1.8;
                    bits.glint(pos, rng.gen_range(0.18..0.34), rng.gen_range(0.2..0.4), col * 1.6);
                }
            }
            _ => {}
        }

        // ---- a yo-yo is on a string
        if let Some(y) = yoyo {
            let Ok((body, rig)) = owners.get(y.owner) else { continue };
            let hand = rig.arm(y.weapon).and_then(|s| places.get(s).ok()).map_or(body.translation, |g| g.translation());
            let taut = pay.get(y.owner).ok().or_else(|| echoes.get(y.owner).ok().map(|e| &e.wprocs)).map_or(0.0, |p| p.payout);
            let c = if taut > 0.95 { WHITE_HOT.lerp(col, 0.4) } else { CREAM };
            // slack, it hangs; paid out for the garrote, it is a bar of light
            let mid = hand.lerp(pos, 0.5) - up * 0.35 * (1.0 - taut);
            let bend = |f: f32| hand.lerp(mid, f).lerp(mid.lerp(pos, f), f);
            if taut > 0.95 {
                bits.beam((0..=8).map(|i| bend(i as f32 / 8.0)), 0.34, col, 0.9);
            } else {
                bits.cord((0..=8).map(|i| bend(i as f32 / 8.0)), 0.045 + 0.04 * taut, c);
            }
        }
    }
}

// ------------------------------------------------------------------ theirs

/// What the horde throws back. Never mistaken for anything of yours: one colour for all of it, a
/// tail that says which way it is going, and a cold star turning in the middle.
#[allow(clippy::type_complexity)]
pub fn theirs(
    time: Res<Time>,
    save: Res<crate::save::MetaSave>,
    mut bits: ResMut<Bits>,
    mut shots: Query<(&mut Transform, Option<&EnemyProjectile>, Option<&MortarShell>), Or<(With<EnemyProjectile>, With<MortarShell>)>>,
) {
    let t = time.elapsed_secs_wrapped();
    let foe = bits.foe;
    for (mut tf, shot, shell) in &mut shots {
        let (at, up) = (tf.translation, tf.translation.normalize_or(Vec3::Y));
        if let Some(s) = shot.filter(|s| s.bolt()) {
            // a Beamer's: nothing but light, as long as it is fast
            let back = at - s.heading.normalize_or_zero() * 4.2;
            if save.accessibility.high_contrast {
                bits.beam([back, at], 0.95, Vec3::ONE * 1.6, 1.0);
            }
            let hot = bits.danger * 1.75;
            bits.beam([back, back.lerp(at, 0.5), at], 0.55, hot, 1.0);
            bits.add(Bit::new(Shape::Glint, at, up, 0.85, 1.0, hot.lerp(WHITE_HOT, 0.7)).spin(t * 9.0, 0.0).held());
            continue;
        }
        // each keeps its own time
        let own = at.x * 0.7 + at.z * 0.9;
        let size = if shell.is_some() { 1.5 } else { 1.0 };
        if !bits.calm {
            tf.scale = Vec3::splat(size * (1.0 + 0.10 * (t * 13.0 + own).sin()));
        }
        tf.rotation = Quat::from_axis_angle(up, t * 5.0) * Quat::from_axis_angle(Vec3::X, t * 3.1);
        let way = shot.map_or(Vec3::ZERO, |s| s.heading * s.speed);
        let back = if shell.is_some() { up * 1.6 } else { -way.normalize_or_zero() * (way.length() * 0.13).clamp(0.6, 2.0) };
        bits.streak(at, at + back, 0.50 * size, foe * 1.25, 0.85);
        bits.add(Bit::new(Shape::Glint, at + up * 0.02, up, 0.36 * size, 1.0, foe.lerp(WHITE_HOT, 0.75)).spin(t * 4.0, 0.0).held());
    }
}

// ------------------------------------------------------------------ swings

/// How long the light of a swing hangs in the air.
const SWOOSH_SECS: f32 = 0.27;

/// A swing of `kind` round `at`, over exactly the ground it hits. `side` is the way Milo swings
/// it (`milo::Anim::hold`): +1 from his right to his left.
#[allow(clippy::too_many_arguments)]
pub fn swing(bits: &mut Bits, at: Vec3, up: Vec3, aim: Vec3, kind: WeaponKind, reach: f32, all_round: bool, side: f32) {
    let Behavior::MeleeArc { arc_deg, range } = kind.def().behavior else { return };
    let reach = if reach > 0.1 { reach } else { range };
    let whole = all_round || arc_deg >= 359.0;
    let arc = if whole { TAU } else { arc_deg.to_radians() };
    let from = Quat::from_axis_angle(up, -side * arc * 0.5) * aim;
    let tint = lin(kind.def().color);
    let life = if whole { SWOOSH_SECS * 1.35 } else { SWOOSH_SECS };
    bits.add(Bit::new(Shape::Swoosh { from, sweep: side * arc * 0.98, inner: 0.50 }, at + up * 0.10, up, reach, life, CREAM * 1.9).to(tint * 1.5));
    if kind == WeaponKind::MegaWrench {
        // it moves enough air to matter
        bits.add(Bit::new(Shape::Swoosh { from, sweep: side * arc * 0.98, inner: 0.72 }, at + up * 0.55, up, reach * 0.80, life * 0.9, WHITE_HOT).to(tint * 1.8));
        let mut rng = rand::thread_rng();
        for i in 0..12 {
            let out = Quat::from_axis_angle(up, i as f32 / 12.0 * TAU + rng.gen_range(-0.2..0.2)) * aim;
            bits.puff(at - up * 0.75 + out * reach * rng.gen_range(0.55..0.8), up, out * rng.gen_range(5.0..9.0) + up * 0.6, rng.gen_range(0.22..0.36), rng.gen_range(0.30..0.45));
        }
    }
}

// ------------------------------------------------------------------ lightning

/// Chain lightning, and the snap of static to whatever hugs you. Photosensitivity: one budget of
/// flashes for the whole screen, whoever they belong to, and each one swells and fades.
pub fn lightning(
    time: Res<Time>,
    mut bits: ResMut<Bits>,
    mut gate: ResMut<crate::fx::FlashGate>,
    mut arcs: MessageReader<Arced>,
    rigs: Query<&Milo>,
    places: Query<&GlobalTransform>,
) {
    let mut allowed = None;
    let mut rng = rand::thread_rng();
    for a in arcs.read() {
        if bits.calm && !*allowed.get_or_insert_with(|| gate.allow(time.elapsed_secs())) {
            continue;
        }
        let col = lin(a.kind.def().color);
        // (what jumps off a cardigan is smaller than what comes out of a coil, and a storm is bigger)
        let big = match a.kind {
            WeaponKind::StormCore => 1.3,
            _ if a.held => 1.0,
            _ => 0.6,
        };
        let (width, life) = if bits.calm { (0.070 * big, PHOTO_ZAP_SECS) } else { (0.105 * big, 0.30) };
        let hand = a
            .held
            .then(|| rigs.get(a.owner).ok().and_then(|m| m.arm(a.kind)).and_then(|s| places.get(s).ok()))
            .flatten()
            .map(|g| g.transform_point(armory::muzzle(a.kind)));
        let mut from = hand.or(a.path.first().copied()).unwrap_or_default();
        bits.of(a.owner, |bits| {
            for (i, to) in a.path.iter().skip(1).enumerate() {
                // it can be seen to jump: each link a frame or two behind the last
                let wait = if bits.calm { 0.0 } else { 0.030 * i as f32 };
                let up = to.normalize_or(Vec3::Y);
                bits.add(Bit::new(Shape::Bolt { to: *to - from }, from, up, width, life, WHITE_HOT).to(col).after(wait));
                if a.held && !bits.calm {
                    // and it sparks where it lands
                    bits.add(Bit::new(Shape::Burst { points: 7 }, *to, up, 0.62 * big, 0.16, WHITE_HOT).to(col * 1.8).spin(rng.gen_range(0.0..TAU), 0.0).after(wait).filler());
                    for _ in 0..3 {
                        let v = (up * rng.gen_range(0.2..1.0) + ball(&mut rng)) * rng.gen_range(5.0..11.0);
                        bits.add(Bit::new(Shape::Spark, *to, up, 0.07, rng.gen_range(0.14..0.28), WHITE_HOT).to(col).vel(v).drag(3.0).after(wait).filler());
                    }
                }
                from = *to;
            }
        });
    }
}

// ------------------------------------------------------------------ beams

/// A laser follows the ground: on a world this small a straight one leaves for space inside
/// twenty metres, and what it burns is measured along the ground.
pub fn beams(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    q: Query<&Beam>,
    owners: Query<(&Transform, Option<&Milo>), Or<(With<Player>, With<Echo>)>>,
    places: Query<&GlobalTransform>,
) {
    let Some(planet) = planet else { return };
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let mut rng = rand::thread_rng();
    for b in &q {
        let Ok((body, rig)) = owners.get(b.owner) else { continue };
        let from = if b.ghost {
            crate::items::ghost_anchor(body, t)
        } else {
            rig.and_then(|m| m.arm(b.weapon))
                .and_then(|s| places.get(s).ok())
                .map_or(body.translation + body.up() * 0.5, |g| g.transform_point(armory::muzzle(b.weapon)))
        };
        let up = from.normalize_or(Vec3::Y);
        // (on a marble light goes right round, and into his own back: `pebble::round`)
        let ring = crate::worlds::pebble::round::ring(planet.kind, b.weapon, planet.radius);
        let far = ring.unwrap_or(b.range);
        let n = ((far / 1.5) as usize).clamp(6, if ring.is_some() { 48 } else { 20 });
        let dirs: Vec<Vec3> = (0..=n).map(|i| sphere::offset_dir(up, b.heading, far * i as f32 / n as f32, planet.radius)).collect();
        // over the bumps, in one smooth line
        let mut high: Vec<f32> = dirs.iter().map(|d| planet.surface(*d) + 0.85).collect();
        for _ in 0..3 {
            let was = high.clone();
            for i in 1..n {
                high[i] = high[i].max((was[i - 1] + was[i] + was[i + 1]) / 3.0);
            }
        }
        let start = from.length();
        let pts: Vec<Vec3> = dirs
            .iter()
            .zip(&high)
            .enumerate()
            .map(|(i, (d, h))| *d * (start + (h - start) * smooth(0.0, 0.22 * b.range / far, i as f32 / n as f32)))
            .collect();

        // snaps open too wide, settles, and pinches out
        let left = b.ticks_left as f32 * 0.12 + b.tick_cd.max(0.0);
        let open = 1.0 + 0.8 * (-b.age * 14.0).exp() - 1.8 * (-b.age * 60.0).exp();
        let shut = smooth(0.0, 0.12, left);
        let shiver = if bits.calm { 1.0 } else { 1.0 + 0.09 * (t * 71.0).sin() };
        let photo = if bits.calm && b.weapon == WeaponKind::DeathRay { PHOTO_WEAPON_ALPHA } else { 1.0 };
        // (out to the edge of its glow it hurts)
        let width = b.width * 2.0 * open * shut * shiver;
        let tint = lin(b.weapon.def().color);
        bits.of(b.owner, |bits| {
            bits.wash(dirs.iter().map(|d| planet.surface_point(*d) + *d * 0.12), b.width * 4.4 * shut, tint, 0.42 * photo);
            bits.laser(finer(&pts, 4), width.max(0.02), tint * 1.25, photo);
            if b.weapon == WeaponKind::DeathRay {
                // more than one wire can hold; and where it went, the ground stays burnt
                bits.coil(finer(&pts, 4), width.max(0.02), tint * 1.25, photo);
                for _ in 0..chance(&mut rng, 46.0 * dt) {
                    let d = dirs[rng.gen_range(1..=n)];
                    bits.scorch(planet.surface_point(d), d, rng.gen_range(0.75..1.35), rng.gen_range(2.2..3.8));
                }
            }

            let end = *pts.last().unwrap_or(&from);
            let end_up = end.normalize_or(up);
            bits.add(Bit::new(Shape::Glint, end, end_up, b.width * 1.5 * shut, 1.0, tint.lerp(WHITE_HOT, 0.5) * photo).spin(t * 9.0, 0.0).held());
            bits.add(Bit::new(Shape::Glint, from, up, b.width * 0.75 * shut, 1.0, WHITE_HOT * photo).spin(-t * 7.0, 0.0).held());
            let back = (pts[n - 1] - end).normalize_or(-b.heading);
            for _ in 0..chance(&mut rng, 46.0 * dt) {
                let v = (back * rng.gen_range(0.2..1.0) + end_up * rng.gen_range(0.2..1.1) + ball(&mut rng) * 0.7) * rng.gen_range(5.0..12.0);
                bits.add(Bit::new(Shape::Spark, end, end_up, 0.09, rng.gen_range(0.2..0.4), WHITE_HOT).to(tint).vel(v).drag(2.0).falls(16.0).filler());
            }
            // the ground smokes where it passed
            for _ in 0..chance(&mut rng, 30.0 * dt) {
                let i = rng.gen_range(1..=n);
                let d = dirs[i];
                bits.puff(planet.surface_point(d), d, d * rng.gen_range(0.6..1.6) + ball(&mut rng), rng.gen_range(0.14..0.26), rng.gen_range(0.35..0.6));
            }
        });
    }
}

/// A smooth line through `pts`, `k` steps to every one of theirs.
fn finer(pts: &[Vec3], k: usize) -> impl Iterator<Item = Vec3> + '_ {
    let at = |i: isize| pts[i.clamp(0, pts.len() as isize - 1) as usize];
    (0..=(pts.len() - 1) * k).map(move |j| {
        let (i, t) = ((j / k) as isize, (j % k) as f32 / k as f32);
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        0.5 * (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t + (b * 3.0 - a - c * 3.0 + d) * t * t * t)
    })
}

/// `x` on average, in whole ones.
fn chance(rng: &mut impl Rng, x: f32) -> usize {
    x as usize + usize::from(rng.gen_range(0.0..1.0) < x.fract())
}

fn ball(rng: &mut impl Rng) -> Vec3 {
    Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0))
}

// ------------------------------------------------------------------ fields

/// The weapons that are a place rather than a shot: a cryo vent's frost and a static cling's
/// crackle round everyone who carries one, and a Brown Note rolling out.
#[allow(clippy::type_complexity)]
pub fn fields(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    who: Query<(Entity, &Transform, Option<&PlayerState>, Option<&Echo>), Or<(With<Player>, With<Echo>)>>,
    notes: Query<&Repulsor>,
) {
    let Some(planet) = planet else { return };
    let (t, dt) = (time.elapsed_secs_wrapped(), time.delta_secs());
    let mut rng = rand::thread_rng();
    for (e, tf, sheet, echo) in &who {
        let Some(s) = sheet.or(echo.map(|e| &e.sheet)).filter(|s| !s.dead) else { continue };
        let dir = tf.translation.normalize_or(Vec3::Y);
        bits.of(e, |bits| {
            for w in &s.weapons {
                let size = w.kind.level_scaling(w.level).2 * s.live_stats().size * s.aura_scale();
                field(bits, &planet, w.kind, size, dir, t, dt);
            }
        });
    }
    for n in &notes {
        bits.of(n.owner, |bits| {
            let col = lin(n.weapon.def().color);
            let k = 1.0 - n.radius / n.max.max(0.1);
            bits.band(Band { dir: n.dir, radius: n.radius, line: 0.30 + 0.35 * k, inner: 2.6, col: col * 1.8, alpha: 0.35 + 0.6 * k, wash: 0.0, teeth: 0, turn: 0.0 });
            // the ground does not want to be there either
            for _ in 0..chance(&mut rng, 90.0 * dt) {
                let out = Quat::from_axis_angle(n.dir, rng.gen_range(0.0..TAU)) * sphere::tangent_frame(n.dir).0;
                let d = sphere::offset_dir(n.dir, out, n.radius, planet.radius);
                let v = out * 7.0 + d * rng.gen_range(1.0..3.0);
                if rng.gen_bool(0.5) {
                    bits.puff(planet.surface_point(d), d, v, rng.gen_range(0.28..0.5), rng.gen_range(0.35..0.6));
                } else {
                    stink(bits, planet.surface_point(d) + d * 0.3, d, v, rng.gen_range(0.24..0.42), rng.gen_range(0.4..0.7));
                }
            }
        });
    }
}

/// One weapon's field round `dir`, this frame's worth of it.
fn field(bits: &mut Bits, planet: &CurrentPlanet, kind: WeaponKind, size: f32, dir: Vec3, t: f32, dt: f32) {
    let mut rng = rand::thread_rng();
    let (tx, bx) = sphere::tangent_frame(dir);
    let col = lin(kind.def().color);
    match kind.def().behavior {
        Behavior::Aura { radius, .. } => {
            let r = radius * size;
            let zero = kind == WeaponKind::AbsoluteZero;
            let breath = 1.0 + 0.02 * (t * 2.3).sin();
            bits.band(Band { dir, radius: r * breath, line: 0.12, inner: 1.1 + 0.12 * r, col: col * 1.7, alpha: 0.85, wash: if zero { 0.30 } else { 0.20 }, teeth: (r * 5.0) as u32, turn: t * 0.10 });
            if zero {
                bits.band(Band { dir, radius: r * 0.62 * breath, line: 0.08, inner: 0.9, col: col * 1.7, alpha: 0.6, wash: 0.0, teeth: (r * 3.0) as u32, turn: -t * 0.16 });
            }
            // the edge of it: breath rolling round, and ice coming up out of the ground
            let frost = col.lerp(Vec3::ONE, 0.7) * 1.7;
            for _ in 0..chance(&mut rng, (1.3 * r) * dt) {
                let out = Quat::from_axis_angle(dir, rng.gen_range(0.0..TAU)) * tx;
                let d = sphere::offset_dir(dir, out, r * rng.gen_range(0.82..1.0), planet.radius);
                let v = out.cross(dir) * rng.gen_range(1.0..2.2) + d * 0.2;
                bits.smoke(planet.surface_point(d), d, v, rng.gen_range(0.24..0.46), rng.gen_range(0.7..1.2), frost, frost * 0.85);
            }
            for _ in 0..chance(&mut rng, (if zero { 1.7 } else { 0.9 } * r) * dt) {
                let out = Quat::from_axis_angle(dir, rng.gen_range(0.0..TAU)) * tx;
                let d = sphere::offset_dir(dir, out, r * rng.gen_range(0.90..1.02), planet.radius);
                let ice = Bit::new(Shape::Spike { lean: out * rng.gen_range(0.1..0.6) + ball(&mut rng) * 0.15 }, planet.surface_point(d), d, rng.gen_range(0.35..0.85), rng.gen_range(0.9..1.6), col.lerp(Vec3::ONE, 0.35));
                bits.add(ice.spin(rng.gen_range(0.0..TAU), 0.0).filler());
            }
            for _ in 0..chance(&mut rng, (3.6 * r) * dt) {
                let out = Quat::from_axis_angle(dir, rng.gen_range(0.0..TAU)) * tx;
                let d = sphere::offset_dir(dir, out, r * rng.gen_range(0.05f32..1.0).sqrt(), planet.radius);
                let p = planet.surface_point(d) + d * rng.gen_range(0.6..2.4);
                bits.add(Bit::new(Shape::Glint, p, d, rng.gen_range(0.09..0.20), rng.gen_range(0.5..1.1), col * 2.0).vel(-d * 0.7 + out.cross(dir) * 0.8).spin(rng.gen_range(0.0..1.5), 1.2).filler());
            }
        }
        Behavior::Hug { radius, .. } => {
            let r = radius * size;
            bits.band(Band { dir, radius: r, line: 0.05, inner: 0.35, col: col * 1.3, alpha: 0.5, wash: 0.10, teeth: 0, turn: 0.0 });
            // sparks that run round the edge looking for something to hold
            if !bits.calm {
                for _ in 0..chance(&mut rng, 11.0 * dt) {
                    let a = rng.gen_range(0.0..TAU);
                    let at = |a: f32, h: f32| {
                        let d = sphere::offset_dir(dir, tx * a.cos() + bx * a.sin(), r * rng_free(a), planet.radius);
                        planet.surface_point(d) + d * h
                    };
                    let (p, q) = (at(a, 0.25), at(a + rng.gen_range(0.35..0.8), rng.gen_range(0.2..1.1)));
                    bits.zap(p, q, 0.028, 0.10, col);
                }
            }
        }
        _ => {}
    }
}

/// A little in and out, so the crackle is not a drawn circle.
fn rng_free(a: f32) -> f32 {
    0.94 + 0.10 * (a * 7.3).sin() * (a * 3.1).cos()
}

/// It is green. It should not be green.
fn stink(bits: &mut Bits, pos: Vec3, up: Vec3, vel: Vec3, size: f32, life: f32) {
    bits.smoke(pos, up, vel, size, life, Vec3::new(0.62, 0.58, 0.16), Vec3::new(0.34, 0.27, 0.09));
}

/// The Sonic Whoopee goes off: three waves of a rude noise, and what comes with it.
pub fn whoopee(bits: &mut Bits, at: Vec3, up: Vec3, aim: Vec3, range: f32, arc: f32) {
    let mut rng = rand::thread_rng();
    let col = Vec3::new(0.95, 0.86, 0.30);
    let from = Quat::from_axis_angle(up, -arc * 0.5) * aim;
    for (i, k) in [1.0, 0.82, 0.62].into_iter().enumerate() {
        bits.add(Bit::new(Shape::Arc { from, sweep: arc, width: 0.11 }, at, up, range * k, 0.34, col * 1.9).to(col).after(0.05 * i as f32));
    }
    for i in 0..9 {
        let a = ((i as f32 + rng.gen_range(0.1..0.9)) / 9.0 - 0.5) * arc;
        let out = Quat::from_axis_angle(up, a) * aim;
        let v = out * range * rng.gen_range(1.6..3.6) + up * rng.gen_range(0.2..1.6);
        stink(bits, at + out * 0.9, up, v, rng.gen_range(0.30..0.58), rng.gen_range(0.40..0.75));
    }
}

/// A bell tolls over `radius` metres: DONG, and the dong that follows it.
pub fn toll(bits: &mut Bits, ground: Vec3, up: Vec3, radius: f32, col: Vec3) {
    for (k, wait) in [(1.0, 0.0), (0.72, 0.13), (0.45, 0.26)] {
        bits.add(Bit::new(Shape::Ring { width: 0.09 }, ground, up, radius * k, 0.55, GOLD.lerp(col, 0.5) * 2.0).to(col).after(wait));
    }
    let mut rng = rand::thread_rng();
    for _ in 0..10 {
        let out = Quat::from_axis_angle(up, rng.gen_range(0.0..TAU)) * sphere::tangent_frame(up).0;
        bits.add(Bit::new(Shape::Glint, ground + out * radius * rng.gen_range(0.2..0.9) + up * rng.gen_range(0.4..2.6), up, rng.gen_range(0.20..0.42), rng.gen_range(0.4..0.8), GOLD * 2.4).after(rng.gen_range(0.0..0.3)).filler());
    }
}

/// Everything the cardigan had been saving up, at once.
pub fn nova(bits: &mut Bits, ground: Vec3, up: Vec3, radius: f32, col: Vec3) {
    let at = ground + up * 1.0;
    bits.ring(ground, up, radius, 0.5, 0.08, col);
    bits.add(Bit::new(Shape::Burst { points: 13 }, at, up, 2.6, 0.26, WHITE_HOT).to(col * 1.8));
    if bits.calm {
        return;
    }
    let mut rng = rand::thread_rng();
    for i in 0..12 {
        let out = Quat::from_axis_angle(up, (i as f32 + rng.gen_range(0.0..0.8)) / 12.0 * TAU) * sphere::tangent_frame(up).0;
        let far = radius * rng.gen_range(0.35..0.8);
        let end = (at + out * far).normalize_or(up) * ground.length() + up * rng.gen_range(0.0..1.6);
        bits.add(Bit::new(Shape::Zap { to: end - at }, at, up, 0.10, rng.gen_range(0.18..0.34), col * 2.4).to(col).after(rng.gen_range(0.0..0.10)));
    }
}

/// Every machine: age bell marks, and hang a halo over (up to BELL_HALO_CAP of) the marked. It
/// is not for them to keep.
pub fn halos(time: Res<Time>, mut bits: ResMut<Bits>, marked: Query<(&BellMark, &Transform, &Enemy)>) {
    let t = time.elapsed_secs_wrapped();
    let gilt = lin(GILT) * 1.5;
    for (m, tf, en) in marked.iter().filter(|(m, ..)| m.secs > 0.0).take(BELL_HALO_CAP) {
        let up = en.dir;
        let (tx, bx) = sphere::tangent_frame(up);
        let r = 0.30 * en.scale.clamp(0.8, 2.6) * smooth(0.0, 0.25, m.secs);
        let mid = tf.translation + up * (en.scale * 0.9 + 0.40 + 0.05 * (t * 4.0 + tf.translation.x).sin());
        bits.cord((0..=12).map(|i| (i as f32 / 12.0 * TAU).sin_cos()).map(|(s, c)| mid + (tx * c + bx * s) * r), 0.075, gilt);
    }
}

/// An evolution comes together: the pieces of it fly in to whoever has it.
pub fn assembly(mut bits: ResMut<Bits>, q: Query<(&EvolvePop, &Transform)>) {
    for (p, tf) in &q {
        let k = p.age / FANFARE_SHARD_SECS;
        if k >= 1.0 {
            continue;
        }
        let up = tf.translation.normalize_or(Vec3::Y);
        let (tx, bx) = sphere::tangent_frame(up);
        let col = p.weapon.map_or(GOLD, |w| lin(w.def().color));
        // slow off the mark, slamming home
        let out = 1.0 - k * k * k;
        for i in 0..FANFARE_SHARDS {
            let a = i as f32 / FANFARE_SHARDS as f32 * TAU + k * 2.6;
            let lift = 0.5 + 0.9 * (i as f32 * 2.399).sin();
            let from = ((tx * a.cos() + bx * a.sin()) * FANFARE_SHARD_RADIUS + up * lift) * out;
            let at = tf.translation + from;
            let c = if i % 2 == 0 { col * 1.8 } else { GOLD * 1.9 };
            bits.add(Bit::new(Shape::Star, at, up, 0.34 + 0.16 * k, 1.0, c).spin(k * 9.0 + i as f32, 0.0).held());
            bits.streak(at, at + from.normalize_or(up) * (0.5 + 2.2 * k), 0.14, c, 0.8);
        }
    }
}

/// Headless self-check: everything that flies has a model to fly as, about the size it hits at,
/// and every barrel ends within arm's reach.
pub fn self_check() -> Result<(), String> {
    // a line that is pulled in keeps its head and loses its tail, by the metre
    let line = [Vec3::ZERO, Vec3::X, Vec3::X * 3.0, Vec3::X * 4.0];
    for (cut, left) in [(0.0, 4.0), (0.25, 3.0), (0.5, 2.0), (0.9, 0.4), (1.0, 0.0)] {
        let pts = pulled_in(&line, cut);
        let long: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
        if pts[0] != line[0] || (long - left).abs() > 1e-3 {
            return Err(format!("a line of 4 m without {cut} of it is {long} m long and begins at {}", pts[0]));
        }
    }
    for kind in WeaponKind::all() {
        let far = armory::muzzle(kind).length();
        if !(far <= 1.0) {
            return Err(format!("{kind:?} fires from {far:.2} m away from the hand"));
        }
        let flies = !matches!(
            kind.def().behavior,
            Behavior::Beam { .. } | Behavior::Chain { .. } | Behavior::Aura { .. } | Behavior::Hug { .. } | Behavior::Cone { .. } | Behavior::Repulsor { .. }
        );
        if !flies {
            continue;
        }
        let model = craft(kind);
        let (mut n, mut size) = (0, 0.0f32);
        for mesh in [model.solid.build(), model.glow.build()] {
            n += mesh.count_vertices();
            if let Some(p) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()) {
                size = p.iter().map(|v| Vec3::from(*v).length()).fold(size, f32::max);
            }
        }
        let size = size * look(kind).size;
        if n < 40 || !(0.25..=1.4).contains(&size) {
            return Err(format!("{kind:?} flies as {n} vertices reaching {size:.2} m"));
        }
    }
    Ok(())
}
