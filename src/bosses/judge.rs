//! JUDGE ANUBOT, Mars: a surveyor's machine that was sent to say whether there was anybody here,
//! and has found everybody guilty of not being.
//!
//! 1. *The verdict.* He stands still, and his lamp goes right round, like a lighthouse. A hill
//!    between him and you is worth more than any distance.
//! 2. *The court.* A wall of dust closes round the two of you; six of his drones take their places
//!    on it as a jury; and wherever the jury looks, the gavel falls.
//! 3. *The sentence.* Two obelisks rise at opposite ends of the world and take turns to fire right
//!    across the face of it. The only shade there is, is his own.
//!
//! **What is shade** is one question (`threat::Ground::shade`): from his lamp, [`LAMP_HIGH`] over
//! the ground, to a man's chest, is there ground, or a rock, in the way? It is asked for whoever is
//! in the light, and for every hand's breadth of the light that is painted on the ground, so what
//! is dark on the ground is dark (`paint::lamplight`). His own shadow is a strip of ground straight
//! behind him, away from whichever obelisk is burning: as wide as he is, [`SHADOW`] metres long.

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::Anubot;
use std::f32::consts::TAU;

pub const PHASES: [Phase; 3] = [
    Phase {
        name: "",
        until: 0.66,
        enter: 2.0,
        moves: &[
            m(Does::Follow, 0.0, 1.2, 0.0),
            m(Does::Verdict, 1.7, 7.0, 0.8),
            m(Does::Follow, 0.0, 1.6, 0.0),
            m(Does::Gavel, 1.3, 0.3, 0.8),
            m(Does::Objection, 0.7, 0.2, 0.9),
        ],
        round: 5,
    },
    Phase {
        name: "THE COURT",
        until: 0.33,
        enter: 2.2,
        moves: &[
            m(Does::Jury, 1.5, 0.3, 0.35),
            m(Does::Jury, 1.35, 0.3, 0.6),
            m(Does::Gavel, 1.2, 0.3, 0.6),
            m(Does::Jury, 1.15, 0.25, 0.15),
            m(Does::Jury, 1.05, 0.25, 0.15),
            m(Does::Jury, 1.0, 0.25, 0.9),
            m(Does::Objection, 0.7, 0.2, 0.8),
        ],
        round: 7,
    },
    Phase {
        name: "THE SENTENCE",
        until: 0.0,
        enter: 2.6,
        moves: &[
            m(Does::Sentence, 2.5, 1.5, 0.5),
            m(Does::Gavel, 1.2, 0.3, 0.7),
            m(Does::Sentence, 2.2, 1.5, 0.4),
            m(Does::Objection, 0.7, 0.2, 0.5),
        ],
        round: 4,
    },
];

/// The light: how far it reaches, half as wide as it is, how high the lamp is while he is bent to
/// it, and how fast it goes round (a little more than once in the time it is on).
pub const BEAM_LENGTH: f32 = 34.0;
pub const BEAM_WIDTH: f32 = 2.4;
pub const LAMP_HIGH: f32 = 4.4;
const TURNS: f32 = 0.98;
/// Straight under the lamp nobody is in the light.
const FOOT: f32 = 3.4;
/// He starts his round this far before whoever he is after.
const BEHIND: f32 = 1.9;

const GAVEL_R: f32 = 7.0;
/// Where the jury looks: how wide the gavel is, how fast they can follow a man, and for how much
/// of the time.
pub const JURY: (f32, f32, f32) = (4.2, 8.6, 0.55);
/// The court: how wide it is when it closes, how far in it has come after so many seconds, and the
/// grace anybody has to come inside.
const COURT: (f32, f32, f32) = (24.0, 15.0, 30.0);
const GRACE: f32 = 3.5;
pub const JURORS: usize = 6;
/// How high over the ground their eyes are.
pub const JUROR_HIGH: f32 = 3.4;
/// His own shadow: half as wide as it is, and how long.
pub const SHADOW: (f32, f32) = (2.4, 15.0);
/// How far round the world the two obelisks stand, and how tall they are.
pub const OBELISK: (f32, f32) = (0.86, 58.0);

/// Judge Anubot's signature: a rotating "Verdict Beam" lighthouse sweep, as his pose and his light
/// read it (it follows from his `Fight`: `follow`).
#[derive(Component, Default)]
pub struct AnubotBeam {
    /// Which way it points (a tangent under him).
    pub way: Vec3,
    /// 0 idle, 1 gathering, 2 burning; and how long it has been.
    pub state: u8,
    pub since: f32,
    /// ...out of how long.
    pub whole: f32,
}

#[derive(Component)]
pub struct AnubotBeamVis {
    pub boss: Entity,
    /// Its outline, for high contrast (bent to the world like the light itself).
    pub hull: Handle<Mesh>,
}

/// Which way the lamp points, a tangent at `up`.
pub fn heading(f: &Fight, up: Vec3) -> Vec3 {
    let turned = match f.step {
        Step::Warn => -0.25 * (1.0 - f.through(Anubot)),
        _ => TURNS * f.t,
    };
    Quat::from_axis_angle(up, turned * f.extra) * flat(f.aim, up)
}

pub(super) fn follow(beam: &mut AnubotBeam, f: &Fight, up: Vec3) {
    let on = f.does(Anubot) == Does::Verdict;
    beam.state = match f.step {
        Step::Warn if on => 1,
        Step::Strike if on => 2,
        _ => 0,
    };
    (beam.since, beam.whole) = (f.t, f.whole(Anubot).max(0.1));
    beam.way = if beam.state > 0 { heading(f, up) } else { f.way };
}

/// The one that burns this time, and the way its light goes where he stands.
pub fn sentence_from(f: &Fight, dir: Vec3) -> (Vec3, Vec3) {
    let pole = obelisks(f)[(f.at / 2) as usize & 1];
    (pole, toward(dir, pole).map_or(f.way, |to| -to))
}

/// Where the two of them stand: `aim` is the one, and the other is as far the other way of `mark`,
/// where the court sat.
pub fn obelisks(f: &Fight) -> [Vec3; 2] {
    let side = toward(f.mark, f.aim).unwrap_or(f.way);
    [1.0f32, -1.0].map(|s| (f.mark * OBELISK.0.cos() + side * s * OBELISK.0.sin()).normalize())
}

/// How far out the wall of dust stands by now.
pub fn court(f: &Fight) -> f32 {
    let k = ((f.clock - f.extra) / COURT.2).clamp(0.0, 1.0);
    // (it comes in from further out while he is still saying so)
    let coming = if f.step == Step::Enter { 1.0 - f.through(Anubot) } else { 0.0 };
    COURT.0 + (COURT.1 - COURT.0) * k * (2.0 - k) + 26.0 * coming * coming
}

/// Where the six of them stand on it.
pub fn juror(f: &Fight, i: usize, radius: f32) -> Vec3 {
    let (x, z) = sphere::tangent_frame(f.mark);
    let a = i as f32 / JURORS as f32 * TAU + f.clock * 0.05;
    sphere::offset_dir(f.mark, x * a.cos() + z * a.sin(), court(f) - 0.6, radius)
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase == 1 => {
            // the bench, and everybody it can hold
            let middle = w.nearest(here).map_or(here, |s| here.lerp(s.dir, 0.5).normalize_or(here));
            (me.f.mark, me.f.extra) = (middle, me.f.clock);
            w.reinforce(here, 8);
        }
        (Step::Enter, _) if me.f.phase == 2 => {
            me.f.mark = here;
            me.f.aim = sphere::offset_dir(here, flat(me.f.way.cross(here), here), 10.0, w.planet.radius);
        }
        (Step::Warn, Does::Verdict) => {
            if let Some(s) = w.nearest(here) {
                // round the way that catches him running
                let round = if here.cross(me.toward(s.dir)).dot(s.vel) < 0.0 { -1.0 } else { 1.0 };
                me.f.extra = round;
                me.f.aim = Quat::from_axis_angle(here, -round * BEHIND) * me.toward(s.dir);
            }
        }
        (Step::Warn, Does::Jury) => {
            if let Some(s) = w.nearest(here) {
                me.f.aim = s.dir;
            }
        }
        (Step::Strike, Does::Objection) => w.spray(me, 12, 9.0, 0.7),
        _ => {}
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let Some(s) = w.nearest(me.e.dir) else { return };
    let to = me.toward(s.dir);
    let speed = me.kind.def().speed;
    let radius = w.planet.radius;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) => me.turn(to, 2.0),
        (Step::Warn | Step::Strike, Does::Verdict) => {
            let look = heading(me.f, me.e.dir);
            me.turn(look, 6.0);
        }
        (Step::Strike, Does::Follow) | (Step::Rest, _) => {
            me.turn(to, 1.8);
            if w.arc(me.e.dir, s.dir) > 3.0 {
                me.go(&w.planet, speed);
            }
        }
        (Step::Warn, Does::Jury) => {
            me.turn(to, 1.4);
            // six of them, and they turn their heads together
            if me.through() < JURY.2 {
                let far = w.arc(me.f.aim, s.dir);
                me.f.aim = sphere::step_toward(me.f.aim, s.dir, far.min(JURY.1 * me.dt) / radius);
            }
        }
        // he turns his back to it: his shadow is for whoever has the nerve
        (Step::Warn, Does::Sentence) => {
            let (_, way) = sentence_from(me.f, me.e.dir);
            me.turn(way, 2.4);
        }
        (Step::Strike, Does::Sentence) => {}
        (Step::Warn, _) => me.turn(to, 1.4),
        _ => {}
    }
    // he stays on his bench
    if me.f.phase == 1 {
        let far = w.arc(me.e.dir, me.f.mark);
        if far > 5.0 {
            me.e.dir = sphere::step_toward(me.e.dir, me.f.mark, (far - 5.0) / radius);
            me.f.way = flat(me.f.way, me.e.dir);
        }
    }
}

pub(super) fn threats(f: &Fight, dir: Vec3, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(Anubot), f.whole(Anubot));
    let light = |way: Vec3| Shape::Light { at: dir, lamp: LAMP_HIGH, way, start: FOOT, long: BEAM_LENGTH, half: BEAM_WIDTH };
    match (f.step, f.does(Anubot)) {
        (Step::Warn, Does::Verdict) => out.push(Threat::coming(light(heading(f, dir)), left, whole)),
        (Step::Strike, Does::Verdict) => out.push(Threat::during(light(heading(f, dir))).worth(1.2)),
        (Step::Warn, Does::Gavel) => out.push(Threat::once(Shape::Disc { at: dir, r: GAVEL_R, hole: GAVEL_R * SLAM_SAFE_FRACTION }, left, whole).worth(1.5)),
        (Step::Warn, Does::Jury) => out.push(Threat::once(Shape::Disc { at: f.aim, r: JURY.0, hole: 0.0 }, left, whole).worth(1.3).throws(5.0, 4.0)),
        (Step::Warn | Step::Strike, Does::Sentence) => {
            let (_, way) = sentence_from(f, dir);
            let flood = Shape::Flood { at: dir, way, half: SHADOW.0, long: SHADOW.1 };
            out.push(if f.step == Step::Warn { Threat::coming(flood, left, whole) } else { Threat::during(flood) }.high(30.0));
        }
        _ => {}
    }
    // outside of the court nobody has any rights at all
    if f.phase == 1 {
        let since = f.clock - f.extra;
        let wall = Shape::Outside { at: f.mark, r: court(f) };
        out.push(if since < GRACE + PHASES[1].enter { Threat::coming(wall, GRACE + PHASES[1].enter - since, 5.7) } else { Threat::during(wall) }.high(40.0).worth(0.45));
    }
}

/// The Verdict Beam as everyone SEES it: the light, and the body that turns to look down it (how
/// he rears up behind it is his tag's: `horde::act`). Runs on host and client alike, off the same
/// `Fight`.
#[allow(clippy::type_complexity)]
pub fn anubot_beam_visuals(
    mut commands: Commands,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    q_boss: Query<(&Enemy, &AnubotBeam)>,
    mut q_vis: Query<(Entity, &AnubotBeamVis, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), Without<AnubotBeam>>,
) {
    for (ve, vis, mut tf, mut visibility, mut mat) in &mut q_vis {
        let Ok((e, beam)) = q_boss.get(vis.boss) else {
            // Its boss is gone (dead, or a client's proxy reaped): the light goes with it.
            commands.entity(ve).try_despawn();
            continue;
        };
        visibility.set_if_neq(if beam.state == 0 { Visibility::Hidden } else { Visibility::Visible });
        if beam.state == 0 {
            continue;
        }
        // a third as wide while it only warns; it bursts open as it burns
        let wide = if beam.state == 2 { 0.3 + 0.7 * (beam.since / 0.12).clamp(0.0, 1.0) } else { 0.3 };
        tf.translation = planet.surface_point(e.dir);
        tf.rotation = sphere::frame_quat(e.dir, beam.way);
        tf.scale = Vec3::new(wide, 1.0, 1.0);
        let want = if beam.state == 2 { &assets.beam_fire_mat } else { &assets.beam_charge_mat };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
    }
}

/// Spawn the (hidden) light that `anubot_beam_visuals` drives for `boss`.
pub(super) fn light(commands: &mut Commands, meshes: &mut Assets<Mesh>, assets: &EnemyAssets, planet: &CurrentPlanet, boss: Entity) {
    let mut light = |fat| meshes.add(horde::bosses::verdict_beam(planet.radius, BEAM_LENGTH, BEAM_WIDTH, fat));
    commands.spawn((
        AnubotBeamVis { boss, hull: light(0.14) },
        Mesh3d(light(0.0)),
        MeshMaterial3d(assets.beam_charge_mat.clone()),
        Transform::default(),
        Visibility::Hidden,
        StageScoped,
    ));
}
