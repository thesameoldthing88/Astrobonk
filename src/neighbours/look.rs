//! How they stand: where their bodies are (`pose`, on every machine and in the headless game too:
//! shots are measured from it) and what those bodies are told (`says`, for `horde::act`).

use super::*;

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

/// EVERY machine: those that do not walk like the crowd, where they are and which way they face.
/// Their limbs are the shader's (`horde::act`).
pub fn pose(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    mut q: Query<(&mut Enemy, &EnemyVis, &mut PoseMemo, &mut Transform, Option<&mut crate::netenemy::NetEnemy>), Without<Buried>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let now = time.elapsed_secs();
    for (mut e, vis, mut memo, mut tf, proxy) in &mut q {
        if !is_one(e.kind) {
            continue;
        }
        if let (EnemyKind::Tidewalker, Some(mut far)) = (e.kind, proxy) {
            // (nobody sees one move: on a joiner's screen either)
            far.shown = far.target;
            e.dir = far.target;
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
            EnemyKind::ChorusNode => {
                // the way it was when it went into the ground: toward whoever was there first
                tf.translation = ground + up * foot;
                tf.rotation = sphere::frame_quat(up, if vis.heading == Vec3::ZERO { facing } else { flat(vis.heading, up) });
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
            EnemyKind::Tidewalker => *tf = gnome::stand(&planet, up, if vis.heading == Vec3::ZERO { facing } else { vis.heading }, e.scale),
            EnemyKind::Graviton | EnemyKind::StaticHerald => {
                // on wheels, and on nothing at all: neither of them bobs
                tf.translation = ground + up * foot;
                tf.rotation = sphere::frame_quat(up, facing);
            }
            EnemyKind::GlowsporeHorror => {
                let towards = if vis.state == pinata::RUNS { memo.heading } else { facing };
                tf.translation = ground + up * foot;
                tf.rotation = crate::horde::come_round(tf.rotation, up, towards, 0.6, dt);
            }
            _ => {}
        }
        tf.scale = Vec3::splat(e.scale);
    }
}
