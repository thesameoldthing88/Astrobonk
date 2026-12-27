//! What is heard of the ice: the ring as it shuts, the breath after it, the crack, and the fountain on
//! the other side of the hill; edges, and whoever holds on to him. On every machine, for its own ears.

use super::cut::{Rink, RinkFx, RinkFxMsg, HUSH, UNDER};
use super::{lay, slide::Stops};
use crate::audio::Desk;
use crate::content::planets::PlanetKind;
use crate::foley::{say_held, Going};
use crate::messages::{Sfx, SfxAt};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player, PlayerId};
use crate::remote::RemoteAstronaut;
use crate::sfx::Hold;
use bevy::prelude::*;
use std::collections::HashMap;

/// A thing that happens beyond the horizon is heard from the edge of it (m): nobody is to miss the
/// second half of his own joke.
const NO_FURTHER: f32 = 15.0;

/// Where `there` is heard from by whoever stands at `here`.
fn within_earshot(planet: &CurrentPlanet, here: Vec3, there: Vec3) -> Vec3 {
    let far = crate::sphere::arc_dist(here, there, planet.radius);
    let way = (there - here * there.dot(here)).normalize_or(crate::sphere::tangent_frame(here).0);
    planet.surface_point(crate::sphere::offset_dir(here, way, far.min(NO_FURTHER), planet.radius))
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn listen(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    rink: Res<Rink>,
    stops: Res<Stops>,
    mut said: MessageReader<RinkFxMsg>,
    me: Query<(Entity, &Player), With<LocalPlayer>>,
    men: Query<(Entity, &PlayerId, Option<&Player>, Option<&RemoteAstronaut>)>,
    mut scraped: Local<HashMap<Entity, bool>>,
    mut dunked: Local<u32>,
    mut out: MessageWriter<SfxAt>,
) {
    let Some(planet) = planet.filter(|p| p.kind == PlanetKind::Brrrr9) else {
        said.clear();
        return;
    };
    let Some((my, me)) = me.iter().next() else { return };
    let whose = |pid: u8| men.iter().find(|(_, id, ..)| id.0 == pid).map(|(e, _, p, r)| (e, p.map(|p| p.dir).or(r.map(|r| r.dir)).unwrap_or(me.dir)));
    for m in said.read() {
        match m.fx {
            RinkFx::Ring { who, ref ring, .. } => {
                let mid = ring.iter().map(|d| Vec3::from(*d)).sum::<Vec3>().normalize_or(me.dir);
                out.write(SfxAt { sfx: Sfx::RingShut, pos: planet.surface_point(mid), db: 0.0, pitch: 0.0, by: whose(who).map(|w| w.0) });
            }
            RinkFx::Hugged { who, many } => {
                if let Some((e, d)) = whose(who) {
                    out.write(SfxAt { sfx: Sfx::Hug, pos: planet.surface_point(d), db: 0.0, pitch: many as f32 - 3.0, by: Some(e) });
                }
            }
            RinkFx::Shaken { who, many } => {
                if let Some((e, d)) = whose(who) {
                    for i in 0..many.min(3) {
                        out.write(SfxAt { sfx: Sfx::Hug, pos: planet.surface_point(d), db: 2.0, pitch: 7.0 + 2.0 * i as f32, by: Some(e) });
                    }
                }
            }
            _ => {}
        }
    }
    let dt = time.delta_secs();
    for h in &rink.holes {
        let passed = |at: f32| h.age >= at && h.age - dt < at;
        if passed(HUSH) {
            out.write(SfxAt { sfx: Sfx::IceGoes, pos: planet.surface_point(h.mid), db: 0.0, pitch: 3.0 - (h.reach * 0.7).min(5.0), by: None });
        }
        if passed(HUSH + UNDER) && h.through > 0 {
            out.write(SfxAt { sfx: Sfx::Fountain, pos: within_earshot(&planet, me.dir, h.exit), db: (h.through as f32).sqrt().min(5.0) - 2.0, pitch: 0.0, by: None });
        }
    }
    if rink.dunked != *dunked {
        if rink.dunked > *dunked {
            out.write(SfxAt { sfx: Sfx::Dunk, pos: planet.surface_point(me.dir), db: 0.0, pitch: 0.0, by: Some(my) });
        }
        *dunked = rink.dunked;
    }
    // ---- both edges at once
    for (e, _, p, _) in &men {
        let hard = stops.at(e) > 0.05;
        let was = scraped.insert(e, hard).unwrap_or(false);
        if let (true, false, Some(p)) = (hard, was, p) {
            out.write(SfxAt { sfx: Sfx::SkateStop, pos: planet.surface_point(p.dir), db: (p.vel_t.length() * 0.35 - 3.0).min(2.0), pitch: 0.0, by: Some(e) });
        }
    }
    scraped.retain(|e, _| men.contains(*e));
}

/// Two blades, for as long as they glide; and the lonely one's engine, wherever it is.
pub fn hum(desk: Res<Desk>, going: Going, planet: Option<Res<CurrentPlanet>>, me: Query<&Player, With<LocalPlayer>>, them: Query<(&crate::bosses::Boss, &crate::bosses::Fight, &crate::enemies::Enemy)>, (mut had, mut runs): (Local<(f32, f32)>, Local<(f32, f32)>)) {
    let here = planet.as_ref().is_some_and(|p| p.kind == PlanetKind::Brrrr9) && going.on();
    let speed = me.iter().next().filter(|p| here && p.grounded && lay::snow(p.dir) < 0.0).map_or(0.0, |p| p.vel_t.length());
    let k = ((speed - 3.0) / 12.0).clamp(0.0, 1.0);
    say_held(&desk, Hold::Glide, if k > 0.0 { (0.25 + 0.75 * k, 0.86 + 0.30 * k) } else { (0.0, 1.0) }, &mut had);
    let kind = crate::content::enemies::BossKind::TheResurfacer;
    let engine = me.iter().next().filter(|_| here).and_then(|p| {
        let (_, f, e) = them.iter().find(|(b, f, _)| b.kind == kind && !crate::bosses::coming(kind, f))?;
        let near = 1.0 - (crate::sphere::arc_dist(p.dir, e.dir, planet.as_ref()?.radius) / 70.0).min(1.0);
        Some((0.18 + 0.82 * near * near, crate::bosses::resurfacer::revs(f)))
    });
    say_held(&desk, Hold::Machine, engine.unwrap_or((0.0, 1.0)), &mut runs);
}
