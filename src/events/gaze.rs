//! Everybody looks at the same thing. A crowd of monsters that stops where it is, turns its back on
//! him and puts its heads back is the best of what an eclipse has to show, and of a whiteout too:
//! it says that something is up there before he has looked for himself.
//!
//! The rules hold them (`super::hold_everyone`); here they only turn. Every machine does it for
//! itself, last of all, after whatever placed the bodies and said what they do (`horde::act`): one
//! after the other, as people in a street do, and back again when it is over.

use super::whiteout::parade::Parade;
use super::{eclipse, whiteout, Event, EventKind};
use crate::bestiary::EnemyVis;
use crate::content::enemies::EnemyKind;
use crate::bosses::CraterpillarSegment;
use crate::enemies::{Buried, Enemy, Stunned};
use crate::events_world::DustStorm;
use crate::horde::{Act, EdgeLight, Fate};
use crate::milo::{Milo, MiloPart};
use crate::planet::CurrentPlanet;
use crate::player::{InputIntent, LocalPlayer, Player};
use crate::run::RunState;
use crate::sphere;
use bevy::mesh::MeshTag;
use bevy::prelude::*;

/// Seconds from the first head that turns to the last, and that one of them takes.
const RIPPLE: f32 = 0.42;
const TURNS: f32 = 0.20;
/// How far back they lean for it, radians (somebody the size of a house, much less), and how far
/// their mouths come open: a third of the way back to a bite, which is as near as anything here
/// gets to awe.
const LEANS: f32 = 0.24;
const AWE: f32 = 0.125;
/// How far back he puts his own head, radians, and the seconds that takes him.
const HIS: f32 = 0.42;
const NODS: f32 = 0.45;

/// Where they look, and since when they have (or have not any more).
#[derive(Default)]
pub struct Sight {
    at: Vec3,
    since: f32,
    until: Option<f32>,
}

/// The bits of a body's tag that a gaze has a say in (`horde::Act::tag`): it stands, looks straight
/// ahead with its mouth a little open, and has no stars before its eyes.
const LEGS: u32 = 7 << 7;
const TURN: u32 = 15 << 10;
const DOES: u32 = 63 << 16;
const FATE: u32 = 3 << 22;

fn struck(tag: u32, awe: f32) -> u32 {
    tag & !(LEGS | TURN | DOES | FATE) | ((awe.clamp(0.0, 1.0) * 31.0).round() as u32) << 16
}

/// What there is to look at, if they are all to look at something; `him` is whoever this screen is for.
fn sight_of(event: &Event, run: &RunState, show: &eclipse::Show, parade: &Parade, him: Option<Vec3>, r: f32) -> Option<Vec3> {
    if event.awe {
        return crate::bosses::hand::show::overhead(run);
    }
    let on = event.now().filter(|_| event.spellbound())?;
    match on.kind {
        EventKind::Eclipse => show.gaze(),
        EventKind::Recess => super::recess::gaze(on, him, r),
        _ => parade.gaze(),
    }
}

/// Every machine with a picture.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn everybody_looks(
    time: Res<Time>,
    event: Res<Event>,
    (run, show, parade, planet): (Res<RunState>, Res<eclipse::Show>, Res<Parade>, Res<CurrentPlanet>),
    me: Query<&Transform, (With<LocalPlayer>, Without<Enemy>)>,
    mut sight: Local<Sight>,
    mut q: Query<(Entity, &Enemy, &mut Transform, &mut MeshTag, Option<&EnemyVis>), (Without<Buried>, Without<crate::interact::Pot>, Without<EdgeLight>, Without<CraterpillarSegment>)>,
    mut edges: Query<(&ChildOf, &mut MeshTag), (With<EdgeLight>, Without<Enemy>)>,
    mut beads: Query<(&CraterpillarSegment, &mut MeshTag), Without<EdgeLight>>,
) {
    let (now, dt) = (time.elapsed_secs(), time.delta_secs());
    if dt <= 0.0 {
        return;
    }
    let at = sight_of(&event, &run, &show, &parade, me.iter().next().map(|tf| tf.translation), planet.radius);
    match at {
        Some(at) => {
            if sight.at == Vec3::ZERO || sight.until.is_some() {
                *sight = Sight { at, since: now, until: None };
            }
            sight.at = at;
        }
        None if sight.at == Vec3::ZERO => return,
        None => {
            let until = *sight.until.get_or_insert(now);
            if now - until > RIPPLE + TURNS {
                sight.at = Vec3::ZERO;
                return;
            }
        }
    }
    let step = |x: f32| x.clamp(0.0, 1.0) * x.clamp(0.0, 1.0) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
    // each in his own time, and the big ones last
    let k = |who: u32, scale: f32| {
        let late = (((who.wrapping_mul(0x9E37_79B9) >> 24) as f32 / 255.0) * 0.7 + (scale - 1.0).clamp(0.0, 1.5) * 0.2) * RIPPLE;
        let slow = TURNS * scale.clamp(1.0, 2.5);
        step((now - sight.since - late) / slow) * (1.0 - sight.until.map_or(0.0, |u| step((now - u - late * 0.8) / slow)))
    };
    for (id, e, mut tf, mut tag, vis) in &mut q {
        let below = vis.is_some_and(|v| e.kind == EnemyKind::Trencher && v.state != EnemyVis::SURFACED);
        let k = k(id.index_u32(), e.scale);
        if below || k <= 0.0 {
            continue;
        }
        let up = e.dir;
        let to = (sight.at - up * sight.at.dot(up)).normalize_or(tf.rotation * Vec3::NEG_Z);
        // (somebody a man high tips his head back; what is as big as a house need not)
        let lean = LEANS / e.scale.max(1.0);
        let was = tf.rotation;
        let looks = was.slerp(sphere::frame_quat(up, to) * Quat::from_rotation_x(lean), k);
        // about its heels, not about its belt
        let heels = Vec3::Y * (0.6 * e.scale * if e.hover > 0.0 { 0.0 } else { 1.0 });
        tf.translation += looks * heels - was * heels;
        tf.rotation = looks;
        if k > 0.5 {
            let new = MeshTag(struck(tag.0, AWE * k));
            tag.set_if_neq(new);
        }
    }
    for (whose, mut tag) in &mut edges {
        if let Ok((id, e, ..)) = q.get(whose.parent()) {
            if k(id.index_u32(), e.scale) > 0.5 {
                let new = MeshTag(struck(tag.0, AWE));
                tag.set_if_neq(new);
            }
        }
    }
    for (_, mut tag) in &mut beads {
        let new = MeshTag(struck(tag.0, 0.0));
        tag.set_if_neq(new);
    }
}

/// Whoever aims for a living.
fn aims(kind: EnemyKind) -> bool {
    matches!(kind, EnemyKind::Spitter | EnemyKind::Beamer | EnemyKind::Lobber | EnemyKind::BeamerPrime | EnemyKind::OrbiterWisp)
}

/// In the dust and in the snow nobody can aim at him (`events_world::InStorm`). Whoever would have
/// liked to can be seen looking for him: over there, or perhaps over there.
#[allow(clippy::type_complexity)]
pub fn they_look_for_him(
    time: Res<Time>,
    event: Res<Event>,
    storm: Res<DustStorm>,
    planet: Res<CurrentPlanet>,
    men: Query<&Transform, (With<Milo>, Without<Enemy>)>,
    mut q: Query<(Entity, &Enemy, &mut Transform), (Without<Buried>, Without<Stunned>, Without<crate::interact::Pot>)>,
    mut lost: Local<f32>,
) {
    let snow = event.on(EventKind::Whiteout).is_some_and(|o| whiteout::blind(o.age));
    let men: Vec<Vec3> = men.iter().map(|tf| tf.translation.normalize_or(Vec3::Y)).collect();
    // (one of them out in the open is enough to be going on with)
    let gone = snow || storm.active && men.iter().all(|m| sphere::arc_dist(*m, storm.dir, planet.radius) < storm.radius);
    let gone = gone && !men.is_empty() && !event.spellbound();
    *lost = (*lost + if gone { 1.0 } else { -1.6 } * time.delta_secs() / 0.6).clamp(0.0, 1.0);
    if *lost <= 0.0 {
        return;
    }
    for (id, e, mut tf) in q.iter_mut().filter(|(_, e, _)| aims(e.kind)) {
        let Some(him) = men.iter().max_by(|a, b| a.dot(e.dir).total_cmp(&b.dot(e.dir))) else { return };
        let to = super::level(*him, e.dir);
        if to == Vec3::ZERO {
            continue;
        }
        // they turn quickly, and then stare at nothing for a while
        let s = (time.elapsed_secs() * 1.25 + id.index_u32() as f32 * 1.7).sin();
        let off = 1.05 * s.signum() * s.abs().powf(0.35);
        let looks = sphere::frame_quat(e.dir, Quat::from_axis_angle(e.dir, off) * to);
        tf.rotation = tf.rotation.slerp(looks, *lost);
    }
}

/// And so does he, for as long as nobody sends him anywhere: he turns to it where he stands, and
/// puts his head back. Whoever moves him has him back at once. (Every body this machine moves
/// itself; the others are turned over the wire, by the machine that moves them.)
pub fn he_looks_too(
    time: Res<Time>,
    event: Res<Event>,
    (run, show, parade, planet): (Res<RunState>, Res<eclipse::Show>, Res<Parade>, Res<CurrentPlanet>),
    mut men: Query<(&Milo, &mut Player, &InputIntent)>,
    mut heads: Query<&mut Transform, (With<MiloPart>, Without<Milo>)>,
    mut back: Local<f32>,
) {
    // (at a recess they end by looking at him: he need not)
    let at = sight_of(&event, &run, &show, &parade, None, planet.radius);
    let step = time.delta_secs() / NODS;
    *back = (*back + if at.is_some() { step } else { -step }).clamp(0.0, 1.0);
    if *back <= 0.0 {
        return;
    }
    let k = *back * *back * (3.0 - 2.0 * *back);
    for (milo, mut p, intent) in &mut men {
        if intent.wish != Vec3::ZERO || p.vel_t.length() > 0.5 || !p.grounded {
            continue;
        }
        if let Some(to) = at.map(|at| super::level(at, p.dir)).filter(|to| *to != Vec3::ZERO) {
            p.facing = to;
        }
        if let Ok(mut head) = heads.get_mut(milo.head()) {
            head.rotation *= Quat::from_rotation_x(HIS * k);
        }
    }
}

pub fn self_check() -> Result<(), String> {
    // the tag is another module's, and this one writes over a part of it: they have to agree
    let busy = Act { phase: 0.3, go: 1.0, turn: 0.5, hit: 2, bite: 0.9, fate: Fate::Stunned, seed: 77, ..default() };
    for (from, bite) in [(busy, AWE), (Act { heat: 0.7, ..busy }, AWE), (busy, 0.0)] {
        let want = Act { go: 0.0, turn: 0.0, bite, heat: 0.0, fate: Fate::Alive, ..from }.tag();
        if struck(from.tag().0, bite) != want.0 {
            return Err("gaze: the horde's tag is laid out differently now".into());
        }
    }
    Ok(())
}
