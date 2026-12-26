//! Two windows, one sky: what has to be true on two machines at once, said in two logs.
//!
//! `--netlog` prints, at every full second of an event, what this machine has of it and where
//! everything in it is at that second, every star as it is sent, and what becomes of its own
//! astronaut: thrown by a devil, back on the ground, hit by a star. `tools/dev/sky_twice.sh` holds a
//! host's log and a joiner's next to each other.
//!
//! `--chase` (with `--dev`) sends this machine's own astronaut to where it happens, again and
//! again: under the star, into the devil (and down again with a slam), into the storm. A bot that
//! walks in circles meets none of them.

use super::stars::{Crater, FallingStar};
use super::{bloom, devils, eclipse, hiccups, level, recess, whiteout, Event, EventFx, EventFxMsg, EventKind, On};
use crate::events_world::DustStorm;
use crate::net::{NetDebug, NetRole};
use crate::planet::CurrentPlanet;
use crate::player::{InputIntent, LocalPlayer, Player};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use crate::techs::MoveTech;
use bevy::prelude::*;

pub fn register(app: &mut App) {
    let here = in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>);
    app.add_systems(
        Update,
        chase
            .after(crate::player::gather_local_input)
            .after(crate::net::bot_input)
            .before(crate::net::send_local_input)
            .before(crate::player::player_input)
            .run_if(here.clone())
            .run_if(|| crate::dev_flag("--chase")),
    )
    .add_systems(Update, tell.after(super::conduct).run_if(here).run_if(|d: Option<Res<NetDebug>>| d.is_some_and(|d| d.log)));
}

/// Where its parts are, as every machine works it out; and one number: how dark it is, how thick
/// the snow, how many metres the wave has run.
fn parts(on: &On, r: f32, storm: &DustStorm, lane: &recess::Lane) -> (Vec<Vec3>, f32) {
    match on.kind {
        EventKind::Eclipse => (vec![on.at], eclipse::shade(on.age)),
        EventKind::Stars => (vec![on.at], 0.0),
        EventKind::Storm => (vec![storm.dir], storm.radius),
        EventKind::Devils => ((0..devils::DEVILS.len()).map(|i| devils::foot(on, i, on.age, r, false)).collect(), 0.0),
        EventKind::Bloom => {
            let hit = bloom::struck(on);
            (vec![hit.map_or(on.at, |h| h.0)], hit.and_then(|h| bloom::front(h.1, r)).map_or(0.0, |f| f.0))
        }
        EventKind::Whiteout => (vec![on.at], whiteout::snow(on.age).0),
        // (where the ball is, or is going to be, and how far it has rolled)
        EventKind::Recess => {
            let b = recess::ball(on, lane, r);
            (vec![b.map_or(on.at, |b| b.dir)], b.map_or(0.0, |b| b.ran))
        }
        // (how many of them are over)
        EventKind::Hiccups => (vec![on.at], hiccups::AT.iter().filter(|at| on.age >= **at).count() as f32),
    }
}

/// What has been said already.
#[derive(Default)]
struct Said {
    seed: Option<u32>,
    second: i32,
    aloft: Option<(f32, f32)>,
    hp: f32,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn tell(
    role: Res<NetRole>,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    (storm, lane): (Res<DustStorm>, Res<recess::Lane>),
    run: Res<RunState>,
    mut fx: MessageReader<EventFxMsg>,
    me: Query<(&Player, &PlayerState, &MoveTech), With<LocalPlayer>>,
    burns: Query<&Crater>,
    mut said: Local<Said>,
) {
    let Some(on) = event.now() else {
        fx.clear();
        return;
    };
    let (what, r) = (on.row().flag, planet.radius);
    let spot = |d: Vec3| format!("({:.3},{:.3},{:.3})", d.x, d.y, d.z);
    if said.seed != Some(on.seed) {
        *said = Said { seed: Some(on.seed), second: -1, ..default() };
        info!("EVENT[{:?}] {what} seed={:08x} seen at {:.2} s of it, {:.1} on the clock", *role, on.seed, on.age, run.timer);
    }
    let second = on.age.floor() as i32;
    if second > said.second {
        said.second = second;
        let then = On { age: second as f32, ..*on };
        let (at, much) = parts(&then, r, &storm, &lane);
        let at: Vec<String> = at.into_iter().map(spot).collect();
        info!("EVENT[{:?}] {what} seed={:08x} second={second} much={much:.2} clock={:.1} at={}", *role, on.seed, run.timer, at.join(";"));
    }
    for m in fx.read() {
        match m.fx {
            EventFx::Star { dir, secs, big } => info!("EVENT[{:?}] star at={} lands={:.1}{}{}", *role, spot(dir), on.age + secs, if big { " big" } else { "" }, if m.from_wire { "" } else { " sent" }),
            EventFx::Tossed { owner, who, dir } => info!("EVENT[{:?}] devil {who} has thrown P{owner} at {}{}", *role, spot(dir), if m.from_wire { ", as I hear" } else { "" }),
        }
    }
    let Some((p, ps, tech)) = me.iter().next() else { return };
    match (&mut said.aloft, tech.lofted) {
        (None, true) => {
            info!("EVENT[{:?}] I am in the air at second {:.1}", *role, on.age);
            said.aloft = Some((on.age, p.height));
        }
        (Some((_, peak)), true) => *peak = peak.max(p.height),
        (Some((since, peak)), false) => {
            info!("EVENT[{:?}] I was {:.1} m up, and {:.1} s", *role, peak, on.age - *since);
            said.aloft = None;
        }
        (None, false) => {}
    }
    let burnt = burns.iter().any(|c| c.age < 1.2 && sphere::arc_dist(c.dir, p.dir, r) < 7.0);
    if ps.hp < said.hp - 4.0 && burnt {
        info!("EVENT[{:?}] I was hit where a star came down: {:.0} -> {:.0}", *role, said.hp, ps.hp);
    }
    said.hp = ps.hp;
}

/// Somebody who has to see it for himself.
fn chase(
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    storm: Res<DustStorm>,
    falling: Query<&FallingStar>,
    mut me: Query<(&Player, &mut InputIntent, &MoveTech), With<LocalPlayer>>,
    mut up: Local<f32>,
    time: Res<Time>,
) {
    let (Some(on), Ok((p, mut i, tech))) = (event.now(), me.single_mut()) else { return };
    let r = planet.radius;
    let far = |d: Vec3| sphere::arc_dist(d, p.dir, r);
    let to = match on.kind {
        EventKind::Devils => {
            // up, a look round, and down on them
            *up = if tech.lofted { *up + time.delta_secs() } else { 0.0 };
            i.slide_held = *up > 2.1;
            i.slide |= *up > 2.1 && *up - time.delta_secs() <= 2.1;
            (!tech.lofted && on.at_work()).then(|| devils::nearest(on, r, p.dir))
        }
        EventKind::Stars => falling.iter().filter(|s| s.left < 1.7 && far(s.dir) < 11.0).min_by(|a, b| far(a.dir).total_cmp(&far(b.dir))).map(|s| s.dir),
        EventKind::Storm => storm.active.then_some(storm.dir).filter(|d| far(*d) > 6.0),
        _ => None,
    };
    if let Some(to) = to {
        i.wish = if far(to) > 0.6 { level(to, p.dir) } else { Vec3::ZERO };
    }
}
