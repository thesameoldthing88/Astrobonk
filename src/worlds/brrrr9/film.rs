//! A film of it (`--dev --autodrop --planet brrrr9 --film skate|cut|hugs|clean`, `film.rs`): half a minute of
//! nothing but skating; a ring from the first cut to the fountain; a row of penguins, and a sharp
//! stop; and the ice after the machine has gone, until he moves.
//!
//! The legs are pressed as a hand would press them. The lens is his own, held low.

use super::cut::Rink;
use super::lay;
use crate::config::*;
use crate::content::enemies::EnemyKind;
use crate::enemies;
use crate::film::{cue, Reel, FPS};
use crate::planet::CurrentPlanet;
use crate::player::{CamRig, InputIntent, LocalPlayer, Player};
use crate::run::scaling::Scaling;
use crate::run::{PlayerState, RunPhase, RunState};
use crate::sphere::{arc_dist, offset_dir, tangent_frame};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// The scene, from which second on, and for how long.
const SCENES: [(&str, f32, f32); 4] = [("skate", 0.3, 30.0), ("cut", 0.2, 9.5), ("hugs", 0.2, 11.0), ("clean", 0.2, 9.0)];

pub fn length(scene: &str) -> Option<(f32, f32)> {
    SCENES.iter().find(|s| s.0 == scene).map(|s| (s.1, s.2))
}

const RING: f32 = 5.0;

fn flat(v: Vec3, up: Vec3) -> Vec3 {
    (v - up * v.dot(up)).normalize_or_zero()
}

/// Where he goes, one after another: a figure over the whole of the rink, out through the gate, and
/// then over every lip that lies on the way, from the low side.
fn way() -> Vec<(Vec3, bool)> {
    let r = &lay::rinks()[0];
    let on = |x: f32, y: f32| (r.spot(Vec2::new(x, y)), false);
    let mut out = vec![on(-6.0, -4.0), on(-14.0, 0.0), on(-9.0, 6.0), on(0.0, 0.0), on(9.0, -6.0), on(14.0, 0.0), on(9.0, 6.0), on(0.0, 1.0), on(-4.0, -7.0), on(-2.0, -14.0)];
    let mut here = out.last().map_or(Vec3::Y, |p| p.0);
    let mut left: Vec<(Vec3, Vec3)> = lay::lips().to_vec();
    while !left.is_empty() && out.len() < 26 {
        let (i, _) = left.iter().enumerate().map(|(i, (d, _))| (i, arc_dist(*d, here, super::RADIUS))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or_default();
        let (d, up) = left.remove(i);
        for (far, hop) in [(-17.0, false), (-7.0, false), (3.2, true), (15.0, false)] {
            out.push((offset_dir(d, up, far, super::RADIUS), hop));
        }
        here = out.last().map_or(d, |p| p.0);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn stage(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    (planet, assets): (Res<CurrentPlanet>, Res<enemies::EnemyAssets>),
    (run, phase): (Res<RunState>, Res<RunPhase>),
    mut rink: ResMut<Rink>,
    mut rig: ResMut<CamRig>,
    mut director: ResMut<enemies::Director>,
    drops: Query<Entity, With<crate::pickups::Pickup>>,
    mut horde: Query<(Entity, &mut enemies::Enemy)>,
    mut me: Query<(&mut Player, &mut PlayerState), With<LocalPlayer>>,
    mut stands: Local<HashMap<Entity, Vec3>>,
) {
    let Ok((mut p, mut ps)) = me.single_mut() else { return };
    if *phase != RunPhase::Playing {
        return;
    }
    (ps.xp, ps.hp) = (-1.0e5, ps.stats.max_hp);
    ps.weapons.clear();
    director.spawn_bank = -50.0;
    let name = reel.scene().to_owned();
    let r = planet.radius;
    let mid = lay::rinks()[0].mid;
    let (x, _) = tangent_frame(mid);
    let t = reel.t();
    if cue(&reel, 0.0) {
        // (nothing lies about that he could pick up on the way)
        for e in &drops {
            commands.entity(e).try_despawn();
        }
        let (from, ahead) = match name.as_str() {
            "skate" => (lay::rinks()[0].spot(Vec2::new(8.0, -8.0)), lay::rinks()[0].spot(Vec2::new(-6.0, -4.0))),
            "cut" => (offset_dir(mid, x, RING, r), offset_dir(mid, Quat::from_axis_angle(mid, 0.5) * x, RING, r)),
            "hugs" => (offset_dir(mid, x, -13.0, r), mid),
            _ => (offset_dir(mid, x, -8.0, r), mid),
        };
        (p.dir, p.height, p.vel_t, p.vel_r, p.grounded) = (from, 0.0, Vec3::ZERO, 0.0, true);
        let ahead = flat(ahead, from);
        if name == "cut" {
            // (he comes along with some way on)
            p.vel_t = flat(mid.cross(x), from) * 9.0;
        }
        (p.facing, p.look) = (ahead, ahead);
        (rig.forward, rig.last_body, rig.unshaken) = (ahead, None, None);
        rig.pitch = if name == "skate" { 0.26 } else { CAM_PITCH - 0.12 };
        rink.tracks.clear();
        let sc = Scaling::for_run(&run, 1);
        let rng = &mut rand::thread_rng();
        let mut put = |kind: EnemyKind, dir: Vec3, elite: bool, reel: &mut Reel| {
            let e = enemies::spawn_enemy_at(&mut commands, &assets, &planet, kind, dir, elite, &sc, rng);
            reel.cast().push(e);
        };
        use EnemyKind::*;
        match name.as_str() {
            "cut" => {
                for (i, kind) in [Shambler, Shambler, Bruiser, Shambler, Spitter, Shambler, Sprinter, Shambler, Shambler, Spitter, Shambler, Sprinter, Shambler, Shambler].into_iter().enumerate() {
                    let a = i as f32 * 2.4;
                    put(kind, offset_dir(mid, Quat::from_axis_angle(mid, a) * x, 3.2 * ((i as f32 + 0.5) / 14.0).sqrt(), r), false, &mut reel);
                }
            }
            "hugs" => {
                for i in 0..10 {
                    put(Shambler, offset_dir(mid, Quat::from_axis_angle(mid, PI * 0.5) * x, i as f32 * 1.4 - 7.0, r), false, &mut reel);
                }
            }
            _ => {}
        }
    }
    // they stand about in there and wait for something to happen
    if name == "cut" && rink.holes.is_empty() {
        for (e, mut en) in &mut horde {
            en.dir = *stands.entry(e).or_insert(en.dir);
        }
    }
    if name == "hugs" && cue(&reel, 0.4) {
        let sc = Scaling::for_run(&run, 1);
        let dir = offset_dir(mid, x, -4.0, r);
        enemies::spawn_enemy_at(&mut commands, &assets, &planet, EnemyKind::Helper, dir, false, &sc, &mut rand::thread_rng());
    }
    if name == "clean" && reel.rolling() && t < 4.6 {
        rink.perfect = true;
        rink.tracks.clear();
    }
    // the lens goes where he goes, the way a hand would take it there: late, and round
    let up = p.dir;
    let now = flat(rig.forward, up);
    let to = match name.as_str() {
        "cut" => Vec3::ZERO,
        _ if p.vel_t.length() > 3.0 => flat(p.vel_t, up),
        _ => Vec3::ZERO,
    };
    if to != Vec3::ZERO && now != Vec3::ZERO {
        let off = up.dot(now.cross(to)).atan2(now.dot(to));
        rig.forward = Quat::from_axis_angle(up, (off * 2.4 / FPS).clamp(-1.7 / FPS, 1.7 / FPS)) * now;
    }
}

fn stunt(reel: Res<Reel>, planet: Res<CurrentPlanet>, rink: Res<Rink>, mut q: Query<(&Player, &mut InputIntent), With<LocalPlayer>>, (mut next, mut line): (Local<usize>, Local<Vec<(Vec3, bool)>>)) {
    let Ok((p, mut i)) = q.single_mut() else { return };
    let (t, r) = (reel.t(), planet.radius);
    let mid = lay::rinks()[0].mid;
    let (x, _) = tangent_frame(mid);
    let ahead = flat(p.vel_t, p.dir);
    match reel.scene() {
        "skate" => {
            if line.is_empty() {
                *line = way();
            }
            let hop = line.get(*next).is_some_and(|w| w.1);
            let (to, _) = line[*next % line.len()];
            let near = arc_dist(p.dir, to, r);
            if near < if hop { 1.8 } else { 4.5 } {
                *next += 1;
            }
            i.wish = flat(to, p.dir);
            // over a lip he goes off it, with all he has
            i.jump = hop && near < 2.2 && p.grounded;
            i.jump_held = hop || !p.grounded;
            // and at the end of it, both edges
            if t > 28.6 {
                (i.wish, i.jump) = (-ahead, false);
                if p.vel_t.length() < 1.0 {
                    i.wish = Vec3::ZERO;
                }
            }
        }
        "cut" => {
            if rink.holes.is_empty() {
                let out = flat(p.dir, mid);
                let far = arc_dist(mid, p.dir, r);
                let round = flat(mid.cross(out), p.dir);
                i.wish = (round - flat(out, p.dir) * ((far - RING) * 0.5 + 0.55).clamp(-1.0, 1.0)).normalize_or(round) * 0.72;
            } else if rink.holes.first().is_some_and(|h| h.age < 0.12) {
                // out of it, and a stop to look
                i.wish = ahead;
            } else if p.vel_t.length() > 0.8 {
                i.wish = -ahead;
            }
        }
        "hugs" => {
            let round = |a: f32| offset_dir(mid, Quat::from_axis_angle(mid, a * TAU) * x, 9.0, r);
            i.wish = if t < 1.6 {
                Vec3::ZERO
            } else if t < 7.4 {
                flat(round(0.5 - (t - 1.0) * 0.10), p.dir)
            } else if t < 8.6 && p.vel_t.length() > 0.6 {
                -ahead
            } else {
                Vec3::ZERO
            };
        }
        _ => i.wish = if t > 4.6 { flat(offset_dir(mid, x, 14.0, r), p.dir) } else { Vec3::ZERO },
    }
}

/// `--film fight` here: on the ice, down the length of it, and not in the snow he has landed in.
fn on_the_rink(reel: Res<Reel>, planet: Res<CurrentPlanet>, bosses: Query<(), With<enemies::Boss>>, mut rig: ResMut<CamRig>, mut me: Query<&mut Player, With<LocalPlayer>>) {
    let Ok(mut p) = me.single_mut() else { return };
    if reel.scene() != "fight" || !bosses.is_empty() || planet.kind != crate::content::planets::PlanetKind::Brrrr9 {
        return;
    }
    let r = &lay::rinks()[0];
    let from = r.spot(Vec2::new(-10.0, 0.0));
    let ahead = flat(r.mid, from);
    (p.dir, p.vel_t, p.facing, p.look) = (from, Vec3::ZERO, ahead, ahead);
    (rig.forward, rig.last_body, rig.unshaken) = (ahead, None, None);
}

/// For `film::FilmPlugin`.
pub fn plugin(app: &mut App) {
    let mine = |reel: Res<Reel>| length(reel.scene()).is_some() && reel.rolling();
    app.add_systems(Update, on_the_rink.before(crate::film::shoot).run_if(in_state(crate::AppState::InRun)).run_if(resource_exists::<CurrentPlanet>));
    app.add_systems(
        Update,
        (stage.before(crate::film::shoot), stunt.after(crate::player::gather_local_input).before(crate::player::player_input).before(crate::film::shoot))
            .run_if(in_state(crate::AppState::InRun))
            .run_if(resource_exists::<CurrentPlanet>)
            .run_if(resource_exists::<Rink>)
            .run_if(mine),
    );
}
