//! What is heard of it. The big moments are small pieces of music that know the scene they belong to
//! (`sfx/sky.rs`): they begin at the same second of it on every machine, because every machine works
//! the seconds out for itself. What goes on for as long as it goes on (a dust devil, a dust storm, the
//! snow) is held as loud as it is near. And the band puts its instruments down (`Event::still`).

use super::{bloom, devils, eclipse, storm, whiteout, Beats, Event, EventKind};
use crate::audio::Desk;
use crate::foley::{say_held, Going};
use crate::messages::{Sfx, SfxMsg};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player};
use crate::sfx::Hold;
use bevy::prelude::*;

pub fn register(app: &mut App) {
    // (whatever the state: what is being held has to be let go of when he leaves)
    app.add_systems(PostUpdate, (cues, holds).chain());
}

/// Once each, at their second.
fn cues(event: Res<Event>, mut beats: Local<Beats>, mut out: MessageWriter<SfxMsg>) {
    let Some(on) = event.now() else { return };
    beats.look(on);
    let row: &[(f32, Sfx)] = match on.kind {
        EventKind::Eclipse => &eclipse::HEARD,
        EventKind::Bloom => &[(0.05, Sfx::Unfold)],
        EventKind::Whiteout => &whiteout::HEARD,
        EventKind::AuroraCurtain => &[(0.2, Sfx::AuroraFalls)],
        EventKind::BlackIce => &[(0.1, Sfx::LightsOut), (1.7, Sfx::Opens)],
        EventKind::Stars | EventKind::Storm | EventKind::Devils => &[],
    };
    for (at, sfx) in row {
        if beats.passed(*at) {
            out.write(SfxMsg(*sfx));
        }
    }
    // (something very large turns over)
    if on.kind == EventKind::BlackIce && on.cue.is_some_and(|(_, at)| beats.passed(at)) {
        out.write(SfxMsg(Sfx::Turns));
    }
    // (when a wave is home is up to whoever set it off)
    if on.kind == EventKind::Bloom && bloom::home(on).is_some_and(|at| beats.passed(at)) {
        out.write(SfxMsg(Sfx::LetGo));
    }
}

/// For as long as they last.
fn holds(
    desk: Res<Desk>,
    going: Going,
    event: Res<Event>,
    planet: Option<Res<CurrentPlanet>>,
    cell: Res<crate::events_world::DustStorm>,
    me: Query<&Player, With<LocalPlayer>>,
    mut had: Local<[(f32, f32); 2]>,
) {
    let on = event.now().filter(|_| going.on());
    let near = on.and_then(|o| {
        let (r, dir) = (planet.as_ref()?.radius, me.iter().next()?.dir);
        match o.kind {
            EventKind::Devils => Some(devils::heard(o, r, dir)),
            // (the same wind with the same crockery in it, only that this one is as big as a town)
            EventKind::Storm => Some((0.85 * storm::about(&cell, r, dir), 0.62)),
            _ => None,
        }
    });
    let snow = on.filter(|o| o.kind == EventKind::Whiteout).map_or(0.0, |o| whiteout::hiss(o.age));
    let [devil, channel] = &mut *had;
    say_held(&desk, Hold::Devil, near.unwrap_or((0.0, 1.0)), devil);
    say_held(&desk, Hold::Snow, (snow, 1.0), channel);
}
