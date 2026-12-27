//! What is knocked about on the ice goes three times as far, and into somebody else; who falls over
//! too, and slides, and so on. And whoever gets a hockey stop in the face stands there and blinks.
//!
//! The crowd is the host's, so all of this is.

use super::lay;
use crate::content::planets::PlanetKind;
use crate::enemies::{Boss, Buried, Enemy, SpatialHash, Stunned};
use crate::interact::Pot;
use crate::messages::{HitBy, HitMsg};
use crate::planet::CurrentPlanet;
use crate::player::{Player, PlayerId};
use crate::run::PlayerState;
use bevy::prelude::*;
use std::collections::HashMap;

/// What takes a blow off a body in a second, on ground (`enemies::tick_enemy`) and on ice.
const GROUND: f32 = 7.0;
const ICE: f32 = GROUND / 3.0;
/// Whoever slides at least this fast takes others with him (m/s), what of it they get and what he
/// keeps, and how long they are down.
const BOWLS: f32 = 4.5;
const GIVES: f32 = 0.90;
const KEEPS: f32 = 0.72;
const DOWN: f32 = 0.8;

/// Seconds a stop has to have gone on before it throws any, how hard it is (m/s²), how far it
/// throws and how much slower it makes them.
pub const STOPS: f32 = 15.0;
const FAN: f32 = 5.0;
const BLINKS: f32 = 0.6;

/// How everybody was going a frame ago, and since when he has been stopping.
#[derive(Resource, Default)]
pub struct Stops(HashMap<Entity, (Vec3, f32, f32)>);

impl Stops {
    /// How long this one has been at it (s).
    pub fn at(&self, who: Entity) -> f32 {
        self.0.get(&who).map_or(0.0, |s| s.1)
    }

    /// And how much of his way it has cost him so far (m/s).
    pub fn lost(&self, who: Entity) -> f32 {
        self.0.get(&who).map_or(0.0, |s| s.2)
    }
}

/// EVERY machine: who is stopping, hard.
pub fn watch(time: Res<Time>, planet: Res<CurrentPlanet>, mut stops: ResMut<Stops>, men: Query<(Entity, &Player, &PlayerState), With<PlayerId>>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    stops.0.retain(|e, _| men.contains(*e));
    for (e, p, ps) in &men {
        let (was, long, lost) = stops.0.get(&e).copied().unwrap_or_default();
        let less = was.length() - p.vel_t.length();
        let hard = less / dt > STOPS && was.length() > 1.2;
        let on_ice = planet.kind == PlanetKind::Brrrr9 && p.grounded && !ps.dead && lay::snow(p.dir) < 0.0;
        stops.0.insert(e, if hard && on_ice { (p.vel_t, long + dt, lost + less) } else { (p.vel_t, 0.0, 0.0) });
    }
}

/// HOST: after everybody's own mover, and on the ice alone.
#[allow(clippy::type_complexity)]
pub fn slide(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    hash: Res<SpatialHash>,
    stops: Res<Stops>,
    men: Query<(Entity, &Player)>,
    mut horde: Query<(Entity, &mut Enemy, &Transform, Has<Stunned>, Has<crate::events::aurora::Rime>), (Without<Buried>, Without<Boss>, Without<Pot>)>,
    mut hit: Local<Vec<(Entity, Vec3)>>,
    mut blows: MessageWriter<HitMsg>,
    mut told: ResMut<super::helper::RinkTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    hit.clear();
    for (id, mut e, tf, ..) in &mut horde {
        let v = e.knock.length();
        if v < 0.3 || e.hover > 0.6 || lay::snow(e.dir) > 0.0 {
            continue;
        }
        // (its mover has just taken off what the ground takes)
        e.knock *= ((1.0 - ICE * dt).max(0.0) / (1.0 - GROUND * dt).max(0.2)).min(2.0);
        if v < BOWLS {
            continue;
        }
        let way = e.knock / v;
        let mut touched = false;
        // (nearer than this and the crowd makes room by itself, and he would be handed back like a parcel)
        let near = 0.9 * e.scale + 0.80;
        for (other, at) in hash.near(tf.translation, near) {
            let to = at - tf.translation;
            if other == id || to.length() > near {
                continue;
            }
            // (only what lies ahead of it, and off to the side it was hit on)
            let side = (to - e.dir * to.dot(e.dir)).normalize_or(way);
            if side.dot(way) < 0.2 {
                continue;
            }
            hit.push((other, (way * 0.6 + side * 0.55).normalize_or(way) * v * GIVES));
            touched = true;
        }
        if touched {
            e.knock *= KEEPS;
        }
    }
    for (id, knock) in hit.drain(..) {
        let Ok((_, mut e, _, stunned, ice)) = horde.get_mut(id) else { continue };
        // (whoever is ice goes to pieces)
        if ice {
            blows.write(HitMsg { source: None, target: id, amount: 1.0, crit: false, knock, by: HitBy::Other });
        }
        if e.hover > 0.6 || e.knock.length() > knock.length() * 0.6 {
            continue;
        }
        let heavy = (e.scale / 1.1).max(1.0);
        e.knock = knock / heavy;
        told.bowled += 1;
        if !stunned && heavy < 1.6 {
            commands.entity(id).try_insert(Stunned { secs: DOWN });
        }
    }
    // ---- the fan
    for (id, p) in &men {
        let long = stops.at(id);
        if long <= 0.0 || long > 0.5 {
            continue;
        }
        let way = p.vel_t.normalize_or_zero();
        for (_, mut e, tf, ..) in &mut horde {
            let to = tf.translation - planet.surface_point(p.dir);
            let far = to.length();
            if far < FAN && to.normalize_or_zero().dot(way) > 0.5 {
                if e.slow < 0.2 {
                    told.sprayed += 1;
                }
                e.slow = e.slow.max(BLINKS);
            }
        }
    }
}
