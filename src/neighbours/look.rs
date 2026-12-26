//! How they stand: where their bodies are (`pose`, on every machine and in the headless game too:
//! shots are measured from it) and what those bodies are told (`says`, for `horde::act`).

use super::*;
use crate::events::devils::{Aloft, Lifted};
use bevy::mesh::MeshTag;

/// What the body of one of them is told that its legs do not say (`horde::act` writes it into the
/// tag, and `horde.wgsl` knows what each of them makes of it).
pub struct Says {
    /// `horde::Act::word`: the number on a display, how full a bag is, how a gnome stands.
    pub word: Option<u32>,
    /// How far along its wind-up is, 0..1.
    pub heat: f32,
    pub dizzy: bool,
    /// It does not walk, ever: no gait, and its seed where that would be.
    pub still: bool,
    /// It bites whoever is in reach, like the crowd does. (The others have ways of their own.)
    pub bites: bool,
}

pub fn says(kind: EnemyKind, vis: Option<&EnemyVis>, memo: Option<&PoseMemo>) -> Option<Says> {
    if !is_one(kind) {
        return None;
    }
    let (vis, age) = (vis.copied().unwrap_or_default(), memo.map_or(0.0, |m| m.age));
    let quiet = Says { word: None, heat: 0.0, dizzy: false, still: false, bites: false };
    Some(match kind {
        // the last second before the next beep it can hardly hold it (its state is its count, so
        // the age of that is how long ago the last one was)
        EnemyKind::ChorusNode => {
            Says { word: Some(vis.state as u32), heat: ((age - NODE_EVERY + 1.0).max(0.0)).min(1.0), still: true, ..quiet }
        }
        EnemyKind::OrbiterWisp => {
            let aims = vis.state == wisp::AIMS;
            Says { heat: if aims { 0.1 + 0.9 * (age / ORBITER_AIM).min(1.0) } else { 0.0 }, dizzy: vis.state == wisp::DIZZY, ..quiet }
        }
        EnemyKind::Graviton => {
            let heat = match vis.state {
                vacuum::WINDS_UP => 0.1 + 0.7 * (age / VAC_WINDUP).min(1.0),
                vacuum::BREATHES => 1.0,
                _ => 0.0,
            };
            Says { word: Some((vis.alt / vacuum::FULL * 127.0).clamp(0.0, 127.0) as u32), heat, ..quiet }
        }
        EnemyKind::Tidewalker => Says { word: Some((vis.state & !gnome::REACHES) as u32), still: true, ..quiet },
        // up goes the arm, not too fast, and there it stays
        EnemyKind::StaticHerald if vis.state == herald::POINTS => Says { heat: 0.62 * (age / 0.45).min(1.0), ..quiet },
        EnemyKind::GlowsporeHorror => quiet,
        _ => Says { bites: true, ..quiet },
    })
}

/// How high the middle of one is that a dust devil lifts from there: a wisp has no feet.
fn rests(e: &Enemy, vis: &EnemyVis) -> f32 {
    if e.kind == EnemyKind::OrbiterWisp { vis.alt + 0.15 * e.scale } else { 0.6 * e.scale }
}

/// HOST: whoever is in a dust devil is lifted from where he stands (`events::devils`). The crowd is
/// put back on its feet every frame before that, and so is whoever steers himself; and until he is
/// down again nobody poses him.
pub fn afloat(planet: Res<CurrentPlanet>, mut q: Query<(&Enemy, &EnemyVis, &mut Transform), (With<Aloft>, With<SelfSteered>)>) {
    for (e, vis, mut tf) in q.iter_mut().filter(|(e, ..)| is_one(e.kind)) {
        tf.translation = planet.surface_point(e.dir) + e.dir * rests(e, vis);
    }
}

/// A JOINER's gnome, as it stands on his machine, and what the host has said of it last.
#[derive(Clone, Copy)]
pub struct Stands {
    dir: Vec3,
    vis: EnemyVis,
    told: EnemyVis,
    /// It is to be somewhere else altogether: for so long he has been waiting to hear how it stands there.
    wait: f32,
}

/// Further off than this from where the host has it, and it goes there whoever looks (metres); but
/// where one is comes ten or fifteen times a second on one lane, and how it stands there on another.
/// So it waits so long for the other half of it, or he would see it change.
const APART: f32 = 6.0;
const OTHER_HALF: f32 = 0.15;

impl Stands {
    /// Nobody sees one move, on a joiner's screen either. His host knows what he had in his picture a
    /// moment ago, and stops it: but by then it has gone a step or two, and he would watch it take
    /// them. So one that is in HIS last picture stays as it is until it is not. (Only not when it has
    /// got hold of somebody, or the day of it.)
    fn still(self, at: Vec3, told: EnemyVis, scale: f32, view: Option<&View>, between: &lens::Between, dt: f32) -> Stands {
        // (what it says now and did not say before: `EnemyVis` is written over by every word of the host's)
        let news = told != self.vis;
        let told = if news { told } else { self.told };
        let there = told.state & gnome::POSE == gnome::FOUND_YOU || told.state & gnome::STONE != 0;
        let far = sphere::arc_dist(self.dir, at, between.planet.radius) > APART;
        if far && !news && self.wait < OTHER_HALF {
            return Stands { wait: self.wait + dt, ..self };
        }
        if there || far || !view.is_some_and(|v| gnome::in_picture(v, self.dir, flat(self.vis.heading, self.dir), scale, between)) {
            return Stands { dir: at, vis: told, told, wait: 0.0 };
        }
        // (but whether its hand is out, the ring on the ground has to know: `gnome::withdraw`)
        let state = self.vis.state & !gnome::REACHES | told.state & gnome::REACHES;
        Stands { dir: self.dir, vis: EnemyVis { state, ..self.vis }, told, wait: 0.0 }
    }
}

/// EVERY machine: those that do not walk like the crowd, where they are and which way they face.
/// Their limbs are the shader's (`horde::act`).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn pose(
    time: Res<Time>,
    (planet, props): (Res<CurrentPlanet>, Res<PropColliders>),
    hush: Res<crate::bosses::Hush>,
    me: Query<(&Lens, &Transform), (With<LocalPlayer>, Without<Enemy>)>,
    mut q: Query<
        (Entity, &mut Enemy, &mut EnemyVis, &mut PoseMemo, &mut Transform, Option<&mut crate::netenemy::NetEnemy>, Has<Lifted>),
        (Without<Buried>, Without<Aloft>),
    >,
    (mut clock, mut stands): (Local<f32>, Local<bevy::platform::collections::HashMap<Entity, Stands>>),
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    if !stands.is_empty() {
        stands.retain(|e, _| q.contains(*e));
    }
    let view = me.single().ok().map(|(lens, tf)| lens.view(tf.translation));
    let between = lens::Between { planet: &planet, props: &props };
    // (when everything stops, whatever hangs in the air stops bobbing, too)
    *clock += if hush.0 { 0.0 } else { dt };
    let now = *clock;
    for (id, mut e, mut vis, mut memo, mut tf, proxy, lifted) in &mut q {
        if !is_one(e.kind) {
            continue;
        }
        if let (EnemyKind::Tidewalker, Some(mut far)) = (e.kind, proxy) {
            // from one place to the next, and nothing in between
            let was = stands.get(&id).copied().unwrap_or(Stands { dir: far.target, vis: *vis, told: *vis, wait: 0.0 });
            let now = was.still(far.target, *vis, e.scale, view.as_ref(), &between, dt);
            stands.insert(id, now);
            (far.shown, e.dir) = (now.dir, now.dir);
            vis.set_if_neq(now.vis);
        }
        let vis = &*vis;
        if lifted {
            // (a joiner's: he has been put where he stands, and as high as he is, by two who add up)
            tf.translation += e.dir * (rests(&e, vis) - 0.6 * e.scale);
            continue;
        }
        let up = e.dir;
        let ground = planet.surface_point(up);
        let foot = 0.6 * e.scale;
        let facing = if memo.facing == Vec3::ZERO { memo.heading } else { memo.facing };
        match e.kind {
            EnemyKind::Splitshroom if vis.state == shroom::HOPS => {
                // head over heels, once, and down on its feet
                let f = (memo.age / SHROOM_HOP.0).clamp(0.0, 1.0);
                let round = f * f * (3.0 - 2.0 * f);
                tf.translation = ground + up * (foot + vis.alt);
                tf.rotation = sphere::frame_quat(up, facing) * Quat::from_rotation_x(-TAU * round);
            }
            EnemyKind::OrbiterWisp => {
                // it hangs there, and leans into the way it is going; dizzy, it lolls about
                let sideways = memo.heading.dot(facing.cross(up));
                let dizzy = vis.state == wisp::DIZZY;
                let bob = (now * 2.3 + e.wobble).sin() * if dizzy { 0.03 } else { 0.12 };
                let roll = if dizzy { (now * 7.0 + e.wobble).sin() * 0.45 } else { -0.24 * sideways };
                let pitch = if dizzy { (now * 5.3).cos() * 0.35 } else { 0.0 };
                // (its middle, not its feet: it has none)
                tf.translation = ground + up * (vis.alt + bob + 0.15 * e.scale);
                memo.spin += (roll - memo.spin) * (1.0 - (-8.0 * dt).exp());
                tf.rotation = sphere::frame_quat(up, facing) * Quat::from_rotation_z(memo.spin) * Quat::from_rotation_x(pitch);
            }
            EnemyKind::ChorusNode | EnemyKind::Tidewalker => (tf.translation, tf.rotation) = rooted(&planet, &e, vis, facing),
            EnemyKind::Graviton | EnemyKind::StaticHerald => {
                // on wheels, and on nothing at all: neither of them bobs
                tf.translation = ground + up * foot;
                tf.rotation = sphere::frame_quat(up, facing);
            }
            EnemyKind::GlowsporeHorror => {
                let towards = if vis.state == pinata::ROCKS { facing } else { memo.heading };
                if vis.state == pinata::LEAPS {
                    // (how high that is, it knows by itself: the news of it comes ten times a second)
                    let (high, round) = pinata::leap(memo.age);
                    tf.translation = ground + up * (foot + high);
                    tf.rotation = sphere::frame_quat(up, towards) * Quat::from_rotation_x(-round);
                } else {
                    tf.translation = ground + up * foot;
                    tf.rotation = crate::horde::come_round(tf.rotation, up, towards, 0.6, dt);
                }
            }
            _ => {}
        }
        tf.scale = Vec3::splat(e.scale);
    }
}

/// Where the two stand that have taken root: an answering machine is up to its cassette in the ground,
/// and looks the way it did when it went in; a garden gnome looks at you.
fn rooted(planet: &CurrentPlanet, e: &Enemy, vis: &EnemyVis, facing: Vec3) -> (Vec3, Quat) {
    let way = if vis.heading == Vec3::ZERO { facing } else { flat(vis.heading, e.dir) };
    let tf = gnome::stand(planet, e.dir, way, e.scale);
    (tf.translation, tf.rotation)
}

/// Those two, and what their bodies were told before anybody else had a say in it.
#[derive(Resource, Default)]
pub struct Unmoved(Vec<(Entity, MeshTag)>);

fn unmoved(kind: EnemyKind) -> bool {
    matches!(kind, EnemyKind::ChorusNode | EnemyKind::Tidewalker)
}

/// A PICTURE, right after `horde::act` has told all of them how to hold themselves.
pub fn remember(q: Query<(Entity, &Enemy, &MeshTag), Without<Buried>>, mut them: ResMut<Unmoved>) {
    them.0.clear();
    them.0.extend(q.iter().filter(|(_, e, _)| unmoved(e.kind)).map(|(id, _, tag)| (id, tag.clone())));
}

/// A PICTURE, last of all: when the sun goes out everybody turns round and puts his head back
/// (`events::gaze`), and a dust devil lifts whoever is light enough (`events::devils`). Those two
/// have not noticed. In the middle of a crowd that looks at the sky somebody looks at you.
pub fn stay_put(
    planet: Option<Res<CurrentPlanet>>,
    them: Res<Unmoved>,
    mut q: Query<(&Enemy, &EnemyVis, &PoseMemo, &mut Transform, &mut MeshTag), Without<Buried>>,
) {
    let Some(planet) = planet else { return };
    for (id, told) in &them.0 {
        let Ok((e, vis, memo, mut tf, mut tag)) = q.get_mut(*id) else { continue };
        let facing = if memo.facing == Vec3::ZERO { memo.heading } else { memo.facing };
        (tf.translation, tf.rotation) = rooted(&planet, e, vis, facing);
        tag.set_if_neq(told.clone());
    }
}
