//! What is heard of it. The big moments are small pieces of music that know the scene they belong to
//! (`sfx/sky.rs`): they begin at the same second of it on every machine, because every machine works
//! the seconds out for itself. What goes on for as long as it goes on (a dust devil, the snow) is held
//! as loud as it is near. And the band puts its instruments down (`Event::still`).

use super::{devils, eclipse, whiteout, Beats, Event, EventKind};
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
        EventKind::Stars | EventKind::Storm | EventKind::Devils => &[],
    };
    for (at, sfx) in row {
        if beats.passed(*at) {
            out.write(SfxMsg(*sfx));
        }
    }
}

/// For as long as they last.
fn holds(
    desk: Res<Desk>,
    going: Going,
    event: Res<Event>,
    planet: Option<Res<CurrentPlanet>>,
    me: Query<&Player, With<LocalPlayer>>,
    mut had: Local<[(f32, f32); 2]>,
) {
    let on = event.now().filter(|_| going.on());
    let near = on.filter(|o| o.kind == EventKind::Devils).and_then(|o| Some(devils::heard(o, planet.as_ref()?.radius, me.iter().next()?.dir)));
    let snow = on.filter(|o| o.kind == EventKind::Whiteout).map_or(0.0, |o| whiteout::hiss(o.age));
    let [devil, channel] = &mut *had;
    say_held(&desk, Hold::Devil, near.unwrap_or((0.0, 1.0)), devil);
    say_held(&desk, Hold::Snow, (snow, 1.0), channel);
}
