//! What one sees of the door: it stands there, it has a lamp, it swings. On machines with a screen
//! only; nothing here is ever read back by a rule. What is painted on the ground round it, its
//! light and the two rings that run round the world when somebody has rung, is painted into the
//! ground (`ground.wgsl`), for whatever is laid over ground this broken the ground comes up through.
//!
//! Two of its habits are its own. As long as it is behind the horizon it turns its front to whoever
//! sits at this machine, so everybody who comes to it comes to a door and not to the edge of a
//! board. And the flap at the bottom moves now and then, as if somebody small had just gone through.

use super::model::{self, FLAP, HINGE, PANE, SHADE, SILL, WINDOW};
use super::{bell, FrontDoor, Rung, Thumb, DONG, HIGH, HOLD, HUSH, LAMP, ROUND};
use crate::config::CAM_PITCH;
use crate::content::planets::PlanetKind;
use crate::ground::{seen_from, GroundMaterial, Laid, Regional};
use crate::messages::{Sfx, SfxAt, SfxMsg};
use crate::milo::{self, Milo};
use crate::passage::LEAVES;
use crate::planet::CurrentPlanet;
use crate::player::{turn_after, CamRig, LocalPlayer, Player, PlayerId, PlayerRig};
use crate::run::RunState;
use crate::save::MetaSave;
use crate::scenery::{mesh, paints, LightMaterial, Tins};
use crate::sets::lumens;
use crate::sphere;
use crate::ui::kit::Kit;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use std::f32::consts::PI;

/// Degrees it stands open once he is down: from the front that is a hand's breadth. And how far it is
/// thrown open for somebody who goes in.
pub const AJAR: f32 = 28.0;
const THROWN: f32 = 84.0;
/// Whoever is as near as this (m) when they leave is seen going in, one after the other: the first
/// this many seconds after the door has been opened, each in this many, and the next so much later.
const NEAR: f32 = 10.0;
const FIRST: f32 = 0.16;
const LEAP: f32 = 0.24;
const NEXT: f32 = 0.09;

pub struct DoorPlugin;

impl Plugin for DoorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Facade>()
            .add_systems(Update, (hang, act, (dress, light_the_ground, ring_out)).chain())
            .add_systems(Update, everybody_turns.after(crate::horde::act).run_if(resource_exists::<CurrentPlanet>))
            .add_systems(Update, puts_out_his_hand.after(act).before(milo::animate))
            .add_systems(Update, look_round.run_if(resource_exists::<CurrentPlanet>))
            .add_systems(
                PostUpdate,
                (turn_round.run_if(in_state(crate::AppState::InRun)), go_in, halos, super::says::say.run_if(resource_exists::<Kit>)).chain().after(crate::player::camera_rig).after(crate::photo::Posing).before(bevy::transform::TransformSystems::Propagate),
            );
    }
}

/// Something that swings and settles, in degrees.
#[derive(Clone, Copy, Default)]
struct Swing {
    at: f32,
    speed: f32,
}

impl Swing {
    fn to(&mut self, want: f32, stiff: f32, damp: f32, dt: f32) {
        // (in short steps: a frame that took a tenth of a second must not throw it off its hinge)
        let n = (dt / 0.008).ceil().max(1.0);
        for _ in 0..n as usize {
            self.speed += ((want - self.at) * stiff - self.speed * damp) * dt / n;
            self.at += self.speed * dt / n;
        }
    }
}

/// How it stands on this machine, and what it is doing.
#[derive(Resource, Default)]
pub struct Facade {
    /// Its foot: up is +Y, its front is +Z.
    foot: Option<Transform>,
    hinge: Swing,
    flap: Swing,
    chimes: Swing,
    /// Seconds till somebody small goes through again.
    small: f32,
    /// 0 the lamp is cold, 1 it is warm; and how bright it is.
    warm: f32,
    burns: f32,
    /// Seconds since the last of the two notes.
    note: f32,
    /// What the ground was told last.
    told: Option<OnTheGround>,
}

impl Facade {
    /// Its foot in the world: up is +Y, its front is +Z.
    pub fn foot(&self) -> Option<Transform> {
        self.foot
    }

    /// The middle of the round window, and a point on its rim, in the world.
    pub fn window(&self) -> Option<(Vec3, Vec3)> {
        let leaf = self.foot? * Transform::from_translation(HINGE);
        Some((leaf.transform_point(WINDOW), leaf.transform_point(WINDOW + Vec3::Y * PANE)))
    }

    /// Metres of doorway that light falls out of: what one sees of the gap from the front, and as
    /// much again from the side.
    fn gap(&self) -> f32 {
        (1.9 * model::WIDE * (1.0 - self.hinge.at.clamp(0.0, 90.0).to_radians().cos())).min(model::WIDE)
    }
}

/// What the ground is told about it (`ground.wgsl` has the same).
#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub struct OnTheGround {
    /// Where it stands, and how bright its lamp is (below nought: there is no door on this world).
    at: Vec4,
    /// Which way it looks, and how wide the gap is that light falls out of, metres.
    way: Vec4,
    /// How far round the world the two notes are (radians; below nought: not yet), how much there is
    /// of them, and how warm the lamp is.
    rung: Vec4,
}

impl Default for OnTheGround {
    fn default() -> Self {
        Self { at: Vec4::new(0.0, 1.0, 0.0, -1.0), way: Vec4::X, rung: Vec4::new(-1.0, -1.0, 0.0, 0.0) }
    }
}

/// Seconds after the bell till a note is `round` the world (radians), and the other way about. It
/// starts off no faster than one can follow, and gets there just the same.
fn arrives(round: f32) -> f32 {
    ROUND * (round.clamp(0.0, PI) / PI).powf(1.0 / 1.45)
}
fn reaches(ago: f32) -> f32 {
    if ago < 0.0 { -1.0 } else { PI * (ago / ROUND).powf(1.45) }
}

#[derive(Component)]
struct Foot;

#[derive(Component, Clone, Copy, PartialEq)]
enum Part {
    Leaf,
    Flap,
    Button,
    Chimes,
    /// What is there while the lamp is cold, and what once it is warm.
    Cold,
    Warm,
    /// The light behind it, and what falls out.
    Doorway,
    Spill,
    /// Real lights: the lamp's, and the one behind the door.
    Lamp,
    Hearth,
}

#[derive(Component)]
struct Halo;

/// Its models, painted for one world's sun, and the light it is allowed to change.
struct Models {
    kind: PlanetKind,
    solid: [(Part, Handle<Mesh>); 8],
    frame: Handle<Mesh>,
    cones: [Handle<Mesh>; 2],
    halos: [Handle<Mesh>; 2],
    doorway: Handle<Mesh>,
    spill: Handle<Mesh>,
}

fn models(kind: PlanetKind, meshes: &mut Assets<Mesh>) -> Models {
    let p = paints(kind);
    let mut m = |d| meshes.add(mesh(d));
    use model::*;
    Models {
        kind,
        frame: m(frame(&p)),
        solid: [
            (Part::Leaf, m(leaf(&p))),
            (Part::Flap, m(flap(&p))),
            (Part::Button, m(button(&p))),
            (Part::Chimes, m(chimes(&p))),
            (Part::Cold, m(bulb(&p, false))),
            (Part::Warm, m(bulb(&p, true))),
            (Part::Cold, m(pane(&p, false))),
            (Part::Warm, m(pane(&p, true))),
        ],
        cones: [m(cone(&p, false)), m(cone(&p, true))],
        halos: [m(halo(&p, false)), m(halo(&p, true))],
        doorway: m(doorway(&p)),
        spill: m(spill(&p)),
    }
}

/// The lights that are this door's own: how much of each there is (`LightMaterial::how`, z).
#[derive(Resource)]
struct Glows {
    cone: Handle<LightMaterial>,
    halo: Handle<LightMaterial>,
    spill: Handle<LightMaterial>,
}

/// Put it up, wherever the layout has left one.
#[allow(clippy::too_many_arguments)]
fn hang(
    mut commands: Commands,
    planet: Option<Res<CurrentPlanet>>,
    fresh: Query<(Entity, &Transform), Added<FrontDoor>>,
    run: Res<RunState>,
    tins: Res<Tins>,
    glows: Option<Res<Glows>>,
    mut look: ResMut<Facade>,
    (mut meshes, mut lights): (ResMut<Assets<Mesh>>, ResMut<Assets<LightMaterial>>),
    mut made: Local<Option<Models>>,
) {
    let (Some(planet), Some((root, tf))) = (planet, fresh.iter().last()) else { return };
    let glows = glows.map(|g| [g.cone.clone(), g.halo.clone(), g.spill.clone()]).unwrap_or_else(|| {
        let mut light = |what: f32| lights.add(LightMaterial { how: Vec4::new(what, 0.35, 0.0, 0.0) });
        let g = [light(1.0), light(4.0), light(4.0)];
        commands.insert_resource(Glows { cone: g[0].clone(), halo: g[1].clone(), spill: g[2].clone() });
        g
    });
    if made.as_ref().is_none_or(|m| m.kind != planet.kind) {
        *made = Some(models(planet.kind, &mut meshes));
    }
    let Some(m) = made.as_ref() else { return };
    let dir = tf.translation.normalize_or(Vec3::NEG_Y);
    // (until he has come near enough to see it, `turn_round` has the last word)
    let front = super::front(planet.kind);
    let foot = Transform::from_translation(planet.surface_point(dir) - dir * 0.02).with_rotation(sphere::frame_quat(dir, -front));
    let (open, warm) = if stands_open(&run, &planet) { (AJAR, 1.0) } else { (0.0, 0.0) };
    *look = Facade { foot: Some(foot), hinge: Swing { at: open, speed: 0.0 }, small: 5.0, warm, burns: 1.0, note: 99.0, ..default() };
    let home = tf.to_matrix().inverse() * foot.to_matrix();
    let shade = Transform::from_translation(SHADE).with_rotation(model::lamp_leans());
    commands.entity(root).with_children(|c| {
        c.spawn((Foot, Transform::from_matrix(home), Visibility::Inherited, Regional { mid: dir, reach: 1.6 / planet.radius, tall: LAMP + 1.2 })).with_children(|c| {
            c.spawn((Mesh3d(m.frame.clone()), MeshMaterial3d(tins.made.clone()), Transform::IDENTITY));
            for (n, (part, mesh)) in m.solid.iter().enumerate() {
                let at = match part {
                    Part::Button => Transform::from_translation(model::BUTTON),
                    Part::Chimes => Transform::from_translation(model::CHIMES),
                    Part::Cold | Part::Warm if n < 6 => shade,
                    Part::Flap => Transform::from_translation(HINGE + FLAP),
                    _ => Transform::from_translation(HINGE),
                };
                // (what is on the leaf goes with it: `dress` places all of them)
                let mut e = c.spawn((*part, Mesh3d(mesh.clone()), MeshMaterial3d(tins.made.clone()), at, Visibility::Inherited));
                if matches!(part, Part::Cold | Part::Warm) && n >= 6 {
                    e.insert(OnTheLeaf);
                }
            }
            for (part, cone, halo) in [(Part::Cold, &m.cones[0], &m.halos[0]), (Part::Warm, &m.cones[1], &m.halos[1])] {
                c.spawn((part, Mesh3d(cone.clone()), MeshMaterial3d(glows[0].clone()), Transform::from_translation(SHADE), NotShadowCaster, NotShadowReceiver, Visibility::Inherited));
                c.spawn((part, Halo, Mesh3d(halo.clone()), MeshMaterial3d(glows[1].clone()), Transform::from_translation(SHADE), NotShadowCaster, NotShadowReceiver, Visibility::Inherited));
            }
            c.spawn((Part::Doorway, Mesh3d(m.doorway.clone()), MeshMaterial3d(tins.made.clone()), Transform::IDENTITY, NotShadowCaster, Visibility::Hidden));
            c.spawn((Part::Spill, Mesh3d(m.spill.clone()), MeshMaterial3d(glows[2].clone()), Transform::IDENTITY, NotShadowCaster, NotShadowReceiver, Visibility::Hidden));
            c.spawn((
                Part::Lamp,
                SpotLight { intensity: 0.0, range: 11.0, radius: 0.0, inner_angle: 0.40, outer_angle: 0.62, shadows_enabled: false, ..default() },
                shade.with_rotation(Quat::from_rotation_x(-PI * 0.5 - 0.10)),
            ));
            c.spawn((
                Part::Hearth,
                PointLight { color: Color::srgb(1.0, 0.72, 0.36), intensity: 0.0, range: 7.0, shadows_enabled: false, ..default() },
                Transform::from_xyz(0.25, SILL + 1.15, 0.75),
            ));
        });
    });
}

/// It goes where the leaf goes.
#[derive(Component)]
struct OnTheLeaf;

/// The one at the camp has never been shut, and one can see that from the stars: whatever the last run
/// thinks about its own (`title` puts the camp up long before there is another).
fn stands_open(run: &RunState, planet: &CurrentPlanet) -> bool {
    run.teleporter_open || planet.kind == PlanetKind::Camp
}

/// What it is doing: how far open, how warm, and whether anything hangs still.
#[allow(clippy::too_many_arguments)]
fn act(
    real: Res<Time<Real>>,
    (run, planet): (Res<RunState>, Option<Res<CurrentPlanet>>),
    save: Res<MetaSave>,
    door: Query<(), With<FrontDoor>>,
    mut look: ResMut<Facade>,
    mut sfx: MessageWriter<SfxMsg>,
    mut placed: MessageWriter<SfxAt>,
    mut was: Local<(bool, f32)>,
) {
    let Some(foot) = look.foot.filter(|_| !door.is_empty()) else {
        if look.foot.is_some() {
            look.foot = None;
        }
        return;
    };
    let dt = real.delta_secs().min(0.05);
    let look = &mut *look;
    let leaving = run.between.filter(|b| b.t < 0.0).map(|b| b.t + LEAVES);
    let open = planet.as_deref().is_some_and(|p| stands_open(&run, p));

    // ---- the hinge
    let last = FIRST + LEAP + NEXT;
    let (want, stiff, damp) = match leaving {
        Some(t) if t < last => (THROWN, 260.0, 26.0),
        // (and that is a good door: it shuts itself, and means it)
        Some(_) => (-6.0, 330.0, 14.0),
        None if open => (AJAR, 46.0, 9.0),
        None => (0.0, 120.0, 20.0),
    };
    let before = look.hinge.at;
    look.hinge.to(want, stiff, damp, dt);
    if look.hinge.at <= 0.0 {
        if before > 0.5 && look.hinge.speed < -60.0 {
            sfx.write(SfxMsg(Sfx::DoorShut));
            look.flap.speed += 900.0;
            look.chimes.speed += 240.0;
        }
        look.hinge = Swing::default();
    }
    let pos = foot.transform_point(Vec3::new(0.3, 1.2, 0.0));
    // (nobody has opened one that was never shut)
    if open && !std::mem::replace(&mut was.0, open) && leaving.is_none() && !planet.is_some_and(|p| p.kind == PlanetKind::Camp) {
        placed.write(SfxAt::new(Sfx::Ajar, pos));
        look.flap.speed += 300.0;
    }
    was.0 = open;

    // ---- the bell
    let ago = run.rung.map_or(-1.0, |r| r.ago);
    look.note += dt;
    for at in [0.0, DONG] {
        if was.1 <= at && ago > at && ago < at + 0.3 {
            look.note = 0.0;
            look.chimes.speed += if at > 0.0 { -420.0 } else { 420.0 };
            look.flap.speed += 260.0;
        }
    }
    was.1 = ago;
    look.chimes.to(0.0, 130.0, 1.6, dt);

    // ---- and nothing in particular
    look.small -= dt;
    if look.small <= 0.0 {
        look.small = 9.0 + 8.0 * rand::random::<f32>();
        look.flap.speed += 520.0;
    }
    look.flap.to(0.0, 85.0, 2.1, dt);

    // ---- the lamp: an old tube, till somebody at home has put the light on
    look.warm = (look.warm + if open { dt / 0.8 } else { -dt / 0.8 }).clamp(0.0, 1.0);
    let calm = save.accessibility.flash_reduction || save.accessibility.photosensitive;
    let t = real.elapsed_secs_wrapped();
    let gives_up = !calm && look.warm < 0.5 && (((t * 11.0).floor() * 78.233).sin() * 43758.547).fract().abs() < 0.045;
    let struck = (-look.note * 4.5).exp() * if calm { 0.25 } else { 1.5 };
    look.burns = (if gives_up { 0.3 } else { 1.0 }) + struck + 0.25 * look.warm;
}

/// Every part of it in its place.
#[allow(clippy::type_complexity)]
fn dress(
    look: Res<Facade>,
    thumb: Res<Thumb>,
    glows: Option<Res<Glows>>,
    mut lights: ResMut<Assets<LightMaterial>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, Option<&mut SpotLight>, Option<&mut PointLight>, Has<OnTheLeaf>)>,
) {
    let Some(glows) = glows.filter(|_| look.foot.is_some()) else { return };
    let leaf = Transform::from_translation(HINGE).with_rotation(Quat::from_rotation_y(look.hinge.at.to_radians()));
    let (gap, warm) = (look.gap(), look.warm > 0.5);
    for (part, mut tf, mut vis, spot, point, on_it) in &mut parts {
        let mut show = |on: bool| {
            vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        };
        match part {
            Part::Leaf => {
                tf.set_if_neq(leaf);
            }
            Part::Flap => {
                tf.set_if_neq(leaf * Transform::from_translation(FLAP).with_rotation(Quat::from_rotation_x(look.flap.at.clamp(-38.0, 38.0).to_radians())));
            }
            Part::Button => {
                tf.translation.z = model::BUTTON.z - 0.022 * (thumb.0 / (HOLD * 0.1)).clamp(0.0, 1.0);
            }
            Part::Chimes => tf.rotation = Quat::from_rotation_z(look.chimes.at.clamp(-22.0, 22.0).to_radians()),
            Part::Cold | Part::Warm => {
                show((*part == Part::Warm) == warm);
                if on_it {
                    tf.set_if_neq(leaf);
                }
            }
            Part::Doorway => {
                show(gap > 0.002);
                tf.set_if_neq(model::light_from(look.hinge.at));
            }
            Part::Spill => {
                show(gap > 0.01);
                // (it is one metre wide, and its right-hand edge is the post the door shuts against)
                *tf = Transform::from_xyz(model::WIDE * 0.5, 0.0, 0.0).with_scale(Vec3::new(gap.clamp(0.02, 1.2), 1.0, 1.0));
            }
            Part::Lamp => {
                if let Some(mut l) = spot {
                    l.color = if warm { Color::srgb(1.0, 0.74, 0.42) } else { Color::srgb(0.66, 0.80, 1.0) };
                    l.intensity = lumens(if warm { 5200.0 } else { 3400.0 } * look.burns, SHADE.y - 1.2);
                }
            }
            Part::Hearth => {
                if let Some(mut l) = point {
                    l.intensity = lumens(7000.0 * (gap / 0.28).clamp(0.0, 1.6), 1.3);
                }
            }
        }
    }
    for (light, much) in [(&glows.cone, look.burns), (&glows.halo, look.burns), (&glows.spill, (gap / 0.10).clamp(0.0, 1.0))] {
        let less = 1.0 - much;
        if lights.get(light).is_some_and(|l| (l.how.z - less).abs() > 0.004) {
            if let Some(l) = lights.get_mut(light) {
                l.how.z = less;
            }
        }
    }
}

/// As long as he has a finger on the bell, that is where his hand is.
fn puts_out_his_hand(look: Res<Facade>, thumb: Res<Thumb>, run: Res<RunState>, mut me: Query<(&mut Milo, &PlayerId), With<LocalPlayer>>) {
    let (Some(foot), Ok((mut milo, id))) = (look.foot, me.single_mut()) else { return };
    if thumb.0 > 0.0 || run.rung.is_some_and(|r| r.by == id.0 && r.ago < 0.35) {
        milo.wants = Some(foot.transform_point(model::BUTTON));
    }
}

/// What of it is painted into the ground: the light under the lamp, what falls out of the door, and
/// the two notes on their way round.
fn light_the_ground(run: Res<RunState>, planet: Option<Res<CurrentPlanet>>, save: Res<MetaSave>, laid: Res<Laid>, mut look: ResMut<Facade>, mut paint: ResMut<Assets<GroundMaterial>>) {
    let Some(planet) = planet else { return };
    let tell = look.foot.map_or_else(OnTheGround::default, |foot| {
        let ago = run.rung.map_or(-1.0, |r| r.ago);
        let ring = |ago: f32| if ago < 0.0 || ago > ROUND + 0.25 { -1.0 } else { reaches(ago) };
        let much = if save.accessibility.flash_reduction || save.accessibility.photosensitive { 0.45 } else { 1.0 };
        OnTheGround {
            at: foot.translation.normalize_or(Vec3::NEG_Y).extend(look.burns),
            way: (foot.rotation * Vec3::Z).extend(look.gap()),
            rung: Vec4::new(ring(ago), ring(ago - DONG), much, look.warm),
        }
    });
    if look.told == Some(tell) {
        return;
    }
    if let Some(m) = laid.paint(planet.kind).and_then(|h| paint.get_mut(h)) {
        m.extension.ground.door = tell;
        look.told = Some(tell);
    }
}

/// The two notes, for whoever is not the one who rang: they come when they come. And everybody's
/// boots feel them.
fn ring_out(
    run: Res<RunState>,
    planet: Option<Res<CurrentPlanet>>,
    me: Query<(&Transform, &PlayerId), With<LocalPlayer>>,
    look: Res<Facade>,
    mut sfx: MessageWriter<SfxMsg>,
    mut shake: ResMut<crate::fx::Shake>,
    mut heard: Local<(bool, bool)>,
) {
    let Some(Rung { by, ago }) = run.rung else {
        *heard = default();
        return;
    };
    let (Some(planet), Ok((tf, id)), Some(foot)) = (planet, me.single(), look.foot) else { return };
    let far = tf.translation.normalize_or(Vec3::Y).angle_between(foot.translation.normalize_or(Vec3::NEG_Y));
    // (whoever comes into a run in the middle of it has missed it)
    if ago > arrives(far) + 0.8 {
        *heard = (true, true);
    }
    let near = (1.0 - far * planet.radius / 60.0).clamp(0.25, 1.0);
    if ago >= arrives(far) && !std::mem::replace(&mut heard.0, true) {
        shake.add(0.26 * near);
        if id.0 != by {
            sfx.write(SfxMsg(Sfx::BellAfar));
        }
    }
    if ago >= arrives(far) + DONG && !std::mem::replace(&mut heard.1, true) {
        shake.add(0.30 * near);
    }
}

/// The bits of a body's tag that somebody who listens has no use for: he stands, looks straight
/// ahead, and does nothing (`horde::Act::tag`).
const IDLE: u32 = 7 << 7 | 15 << 10 | 63 << 16 | 3 << 22;

/// Every head turns, one after the other as the first note comes past, towards where it came from.
/// The rules hold them (`super::hold_still`); here they only turn, on every machine for itself, last
/// of all, after whatever placed them.
#[allow(clippy::type_complexity)]
fn everybody_turns(
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    time: Res<Time>,
    mut q: Query<
        (Entity, &crate::enemies::Enemy, &mut Transform, &mut bevy::mesh::MeshTag),
        (Without<crate::enemies::Buried>, Without<crate::interact::Pot>, Without<crate::horde::EdgeLight>, Without<crate::bosses::CraterpillarSegment>),
    >,
    mut edges: Query<(&ChildOf, &mut bevy::mesh::MeshTag), (With<crate::horde::EdgeLight>, Without<crate::enemies::Enemy>)>,
) {
    let Some(rung) = run.rung.filter(|r| r.ago < HUSH + 0.6) else { return };
    if time.delta_secs() <= 0.0 {
        return;
    }
    let door = super::stands(planet.kind);
    let ease = |x: f32| x.clamp(0.0, 1.0) * x.clamp(0.0, 1.0) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
    let k = |who: u32, dir: Vec3, scale: f32| {
        let dice = (who.wrapping_mul(0x9E37_79B9) >> 24) as f32 / 255.0;
        let slow = 0.17 * scale.clamp(1.0, 2.5);
        ease((rung.ago - arrives(dir.angle_between(door)) - 0.03 - 0.16 * dice) / slow) * (1.0 - ease((rung.ago - HUSH - 0.25 * dice) / slow))
    };
    for (id, e, mut tf, mut tag) in &mut q {
        // (held like that they would have spirals in their eyes: they are listening)
        if rung.ago < HUSH {
            tag.set_if_neq(bevy::mesh::MeshTag(tag.0 & !IDLE | 3 << 16));
        }
        let k = k(id.index_u32(), e.dir, e.scale);
        if k <= 0.0 {
            continue;
        }
        let up = e.dir;
        let to = (door - up * door.dot(up)).normalize_or(tf.rotation * Vec3::NEG_Z);
        let was = tf.rotation;
        // (up on their toes, a little, to see over the edge of the world)
        let looks = was.slerp(sphere::frame_quat(up, to) * Quat::from_rotation_x(-0.10 / e.scale.max(1.0)), k);
        let heels = Vec3::Y * (0.6 * e.scale * if e.hover > 0.0 { 0.0 } else { 1.0 });
        tf.translation += looks * heels - was * heels;
        tf.rotation = looks;
    }
    for (whose, mut tag) in &mut edges {
        if rung.ago < HUSH && q.contains(whose.parent()) {
            tag.set_if_neq(bevy::mesh::MeshTag(tag.0 & !IDLE | 3 << 16));
        }
    }
}

/// As long as it is behind the horizon it turns its front to him.
fn turn_round(
    time: Res<Time<Real>>,
    planet: Option<Res<CurrentPlanet>>,
    cam: Query<&Transform, (With<PlayerRig>, Without<Foot>)>,
    roots: Query<&Transform, (With<FrontDoor>, Without<Foot>, Without<PlayerRig>)>,
    mut look: ResMut<Facade>,
    mut foot: Query<(&mut Transform, &ChildOf), With<Foot>>,
) {
    let (Some(planet), Ok(cam), Some(stands)) = (planet, cam.single(), look.foot) else { return };
    let (eye, dir) = (cam.translation, stands.translation.normalize_or(Vec3::NEG_Y));
    let arc = eye.normalize_or(Vec3::Y).angle_between(dir);
    let seen = |tall: f32| arc < seen_from(eye.length(), planet.radius, tall);
    if seen(HIGH + 0.3) {
        return;
    }
    let to = eye - dir * eye.dot(dir);
    let Some(way) = to.try_normalize() else { return };
    // (square on, but for a little: a door seen dead ahead is a picture of a door)
    let want = sphere::frame_quat(dir, -(Quat::from_axis_angle(dir, 0.32) * way));
    // while its lamp can be seen it does it slowly
    let turned = if seen(LAMP + 1.2) { stands.rotation.rotate_towards(want, 0.5 * time.delta_secs()) } else { want };
    if turned == stands.rotation {
        return;
    }
    let stands = stands.with_rotation(turned);
    look.foot = Some(stands);
    for (mut tf, on) in &mut foot {
        if let Ok(root) = roots.get(on.parent()) {
            *tf = Transform::from_matrix(root.to_matrix().inverse() * stands.to_matrix());
        }
    }
}

/// The halo of the lamp looks at the eye, and is never smaller than one can see: it comes over the
/// horizon before the door does, and says that there is one.
fn halos(cam: crate::title::Looker, look: Res<Facade>, mut q: Query<&mut Transform, With<Halo>>) {
    let (Some(cam), Some(foot)) = (cam.eye(), look.foot) else { return };
    let at = foot.transform_point(SHADE);
    let to = cam.translation() - at;
    let far = to.length();
    let turn = foot.rotation.inverse() * Transform::IDENTITY.looking_to(-to.normalize_or(Vec3::Y), cam.up()).rotation;
    for mut tf in &mut q {
        // (a hand in front of the bulb, or the shade would cut it in half)
        *tf = Transform::from_translation(SHADE + foot.rotation.inverse() * to.normalize_or(Vec3::Y) * 0.55).with_rotation(turn).with_scale(Vec3::splat(2.0 + far * 0.055));
    }
}

/// Whoever is at the door when somebody goes in turns his eyes to it, from wherever he was looking:
/// the dark is going to close on its window.
fn look_round(time: Res<Time<Real>>, run: Res<RunState>, planet: Res<CurrentPlanet>, me: Query<&Player, With<LocalPlayer>>, mut rig: ResMut<CamRig>) {
    let Some(into) = run.between.filter(|b| b.t < 0.0).map(|b| b.t + LEAVES) else { return };
    let (Ok(me), door) = (me.single(), super::stands(planet.kind)) else { return };
    if sphere::arc_dist(me.dir, door, planet.radius) > NEAR {
        return;
    }
    let (dt, rate) = (time.delta_secs().min(0.05), 7.0 * (into / 0.25).clamp(0.0, 1.0));
    rig.forward = turn_after(rig.forward, door - me.dir, me.dir, rate, dt);
    rig.pitch += (CAM_PITCH - 0.06 - rig.pitch) * (1.0 - (-rate * dt).exp());
}

/// He goes in. (His body stands where it stood: the world does not run any more. It is the picture
/// of him that takes the last three steps, in one.)
#[allow(clippy::type_complexity)]
fn go_in(
    run: Res<RunState>,
    planet: Option<Res<CurrentPlanet>>,
    look: Res<Facade>,
    mut squad: Query<(Entity, &mut Transform, &mut Visibility), (With<crate::milo::Milo>, Or<(With<LocalPlayer>, With<crate::remote::RemoteAstronaut>, With<crate::player::Player>)>, Without<PlayerRig>, Without<Foot>, Without<FrontDoor>)>,
    mut order: Local<Vec<(Entity, Transform)>>,
) {
    let into = run.between.filter(|b| b.t < 0.0).map(|b| b.t + LEAVES);
    let (Some(into), Some(planet), Some(foot)) = (into, planet, look.foot) else {
        if !order.is_empty() {
            for (e, _) in order.drain(..) {
                if let Ok((_, _, mut vis)) = squad.get_mut(e) {
                    vis.set_if_neq(Visibility::Inherited);
                }
            }
        }
        return;
    };
    if order.is_empty() {
        let door = foot.translation;
        *order = squad.iter().map(|(e, tf, _)| (e, *tf)).filter(|(_, tf)| sphere::arc_dist(tf.translation.normalize_or(Vec3::Y), door.normalize_or(Vec3::Y), planet.radius) < NEAR).collect();
        order.sort_by(|a, b| a.1.translation.distance_squared(door).total_cmp(&b.1.translation.distance_squared(door)));
    }
    for (n, (e, from)) in order.iter().enumerate() {
        let Ok((_, mut tf, mut vis)) = squad.get_mut(*e) else { continue };
        let k = ((into - FIRST - n as f32 * NEXT) / LEAP).clamp(0.0, 1.0);
        if k >= 1.0 {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let inside = foot.transform_point(Vec3::new(0.05, SILL + 0.72, -0.30));
        let way = (inside - from.translation).normalize_or(foot.rotation * Vec3::NEG_Z);
        let up = foot.rotation * Vec3::Y;
        let turned = sphere::frame_quat(up, (way - up * way.dot(up)).normalize_or(foot.rotation * Vec3::NEG_Z));
        // off with a duck, through with a stretch
        let go = k * k * (3.0 - 2.0 * k);
        let long = 1.0 + 0.32 * (k * PI).sin() - 0.16 * (1.0 - (k * 5.0).min(1.0)) * (into > 0.03) as u32 as f32;
        *tf = Transform {
            translation: from.translation.lerp(inside, go) + up * 0.42 * (go * PI).sin(),
            rotation: from.rotation.slerp(turned, (into / FIRST).clamp(0.0, 1.0)),
            scale: from.scale * Vec3::new(1.0 - 0.12 * (k * PI).sin(), 1.0 - 0.10 * (k * PI).sin(), long) * (1.0 - 0.25 * go),
        };
    }
}

/// Is what is seen and heard of the bell the same thing? (The rest one has to look at.)
pub fn self_check() -> Result<(), String> {
    for round in [0.0, 0.3, 1.0, 2.0, PI] {
        if (reaches(arrives(round)) - round).abs() > 1e-3 {
            return Err(format!("a note that is {round:.1} round the world when it arrives has been to {:.2}", reaches(arrives(round))));
        }
    }
    if arrives(PI) != ROUND || FIRST + LEAP + 3.0 * NEXT > LEAVES {
        return Err("four of them do not get through the door before it is dark".into());
    }
    let rings = [bell::here(0), bell::afar(0)].map(|t| t.frames() as f32 / crate::synth::SR);
    if rings.iter().any(|s| *s < HUSH) {
        return Err(format!("the bell is over ({rings:.1?} s) before anybody has turned back"));
    }
    Ok(())
}
