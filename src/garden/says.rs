//! WHAT IS HEARD. Nothing, to begin with: the band has put down its instruments (`music`), there is
//! air in the grass, and a bird. Then her voice in his helmet, faint; and nearer the house more of it
//! comes from the house.
//!
//! What is said at the window and in the grass stands in one table with the second it is said at
//! ([`LINES`]). The lines are written, and nobody has recorded them yet, so each of them has the time
//! it takes to say it, and the silences are as long as they are meant to be. Every machine says them
//! for itself, off the same clock (`evening`).

use super::evening::{self as ev, Act, Evening};
use crate::audio::Desk;
use crate::messages::{Sfx, SfxAt, SfxMsg};
use crate::milo::Milo;
use crate::mixer::Cmd;
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player};
use crate::run::RunState;
use crate::sfx::Hold;
use crate::voice::Control;
use crate::AppState;
use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (speaks.before(crate::voice::cue_the_actors), sounds.before(crate::foley::play_placed), air).run_if(in_state(AppState::InRun)))
        .add_systems(OnExit(AppState::InRun), |desk: Res<Desk>| desk.say(Cmd::Hold(Hold::Meadow, 0.0, 1.0)));
}

/// What is said, and how many seconds into which act.
pub const LINES: [(Act, f32, &str); 8] = [
    (Act::Window, ev::YES_YES, "home_yes"),
    (Act::Window, ev::TUESDAY, "home_tuesday"),
    (Act::Window, ev::EARLY, "home_early"),
    (Act::Window, ev::NOT_HERE, "home_not_here"),
    (Act::Window, ev::LONG_WAY, "home_long_way"),
    (Act::Window, ev::PACKED, "home_packed"),
    (Act::Lies, ev::A_MINUTE, "home_minute"),
    (Act::Lies, ev::ANOTHER, "home_another"),
];
/// When she calls him while he is still out there (s after his boots are in the grass), and how long
/// she waits before she tries again.
const CALLS: f32 = 7.5;
const AGAIN: f32 = 23.0;
/// So near (m) one hears it through the window, and not over the radio.
const EARSHOT: f32 = 6.2;

/// What is due between two looks at the clock.
fn due(was: &Evening, now: &Evening) -> Option<&'static str> {
    let from = if was.act == now.act { was.t } else { -1.0 };
    LINES.iter().rev().find(|(act, at, _)| *act == now.act && from < *at && *at <= now.t).filter(|(_, at, _)| now.t < at + 1.5).map(|l| l.2)
}

/// Where her voice comes from.
fn at_the_sill(planet: &CurrentPlanet) -> Vec3 {
    let dir = super::spot(super::place::WINDOW.x, -0.3);
    planet.surface_point(dir) + dir * super::place::WINDOW.y
}

/// What he has heard of her so far, out there.
#[derive(Default)]
pub struct Calls {
    was: Option<Evening>,
    n: u32,
    next: f32,
    rang: u8,
}

/// Every machine: her.
fn speaks(
    desk: Res<Desk>,
    run: Res<RunState>,
    planet: Option<Res<CurrentPlanet>>,
    ear: crate::audio::Ear,
    me: Query<&Player, With<LocalPlayer>>,
    control: Option<ResMut<Control>>,
    mut c: Local<Calls>,
) {
    let (Some(planet), Some(mut control), Ok(p)) = (planet, control, me.single()) else { return };
    if run.stage != crate::content::journey::HOME {
        *c = Calls::default();
        return;
    }
    let e = run.evening;
    let was = c.was.replace(e).unwrap_or(e);
    let sill = at_the_sill(&planet);
    let (pan, db) = ear.place(sill);
    let from_there = |control: &mut Control, id: &str| control.line_from(id, 0.7 * pan, 0.5 * db);
    if e.act == Act::Walk {
        if was.act != Act::Walk || was.t > e.t + 1.0 {
            *c = Calls { was: c.was, ..default() };
        }
        if e.rang > c.rang {
            // somebody is at the door, and she is working
            c.rang = e.rang;
            c.next = e.t + AGAIN;
            if control.forget() {
                desk.say(Cmd::Quiet);
            }
            from_there(&mut control, if e.rang == 1 { "home_door_1" } else { "home_door_2" });
        } else if e.t > c.next.max(CALLS) && run.rung.is_none() && !control.busy() {
            let near = crate::sphere::arc_dist(p.dir, sill.normalize(), planet.radius) < EARSHOT;
            match (c.n == 0, near) {
                (true, false) => control.line("home_call_1"),
                (true, true) => from_there(&mut control, "home_call_2"),
                (false, false) => control.line("home_call_3"),
                (false, true) => from_there(&mut control, "home_call_4"),
            }
            c.n += 1;
            c.next = e.t + AGAIN;
        }
        return;
    }
    // his helmet and the glass: whatever she was saying into that microphone, she has stopped
    if e.act == Act::Window && was.t < ev::KNOCK && e.t >= ev::KNOCK && control.forget() {
        desk.say(Cmd::Quiet);
    }
    if let Some(id) = due(&was, &e) {
        // (whoever has asked to go on does not get the rest of what he has passed over)
        if control.forget() {
            desk.say(Cmd::Quiet);
        }
        from_there(&mut control, id);
    }
    if e.act == Act::Dark && was.act != Act::Dark && control.forget() {
        desk.say(Cmd::Quiet);
    }
}

/// When the bird in the oak has something to say, in seconds: not at the window, where it is about
/// her, and not once she has asked for another minute.
fn sings(was: &Evening, now: &Evening) -> bool {
    const WALK: [f32; 9] = [2.2, 5.4, 14.0, 17.2, 27.5, 39.0, 42.6, 58.0, 71.0];
    const COMES: [f32; 5] = [4.5, 13.0, 16.4, 31.0, 47.0];
    const LIES: [f32; 2] = [8.2, 10.6];
    let of: &[f32] = match now.act {
        Act::Walk => &WALK,
        Act::Comes => &COMES,
        Act::Lies => &LIES,
        _ => return false,
    };
    let from = if was.act == now.act { was.t } else { -1.0 };
    of.iter().any(|at| from < *at && *at <= now.t && now.t < at + 0.5)
}

/// Every machine: everything else there is to hear.
fn sounds(
    run: Res<RunState>,
    planet: Option<Res<CurrentPlanet>>,
    me: Query<(&Transform, Option<&Milo>), With<LocalPlayer>>,
    (mut sfx, mut placed): (MessageWriter<SfxMsg>, MessageWriter<SfxAt>),
    mut last: Local<Option<Evening>>,
) {
    let (Some(planet), Ok((at, _))) = (planet, me.single()) else { return };
    if run.stage != crate::content::journey::HOME {
        *last = None;
        return;
    }
    let e = run.evening;
    let was = last.replace(e).unwrap_or(e);
    let past = |act: Act, t: f32| e.act == act && e.t >= t && e.t < t + 0.5 && (was.act != act || was.t < t);
    if sings(&was, &e) {
        // (halfway up the tree)
        let (x, z) = super::OAK;
        let dir = super::spot(x, z);
        placed.write(SfxAt::new(Sfx::Bird, planet.surface_point(dir) + dir * 4.0));
    }
    let sill = at_the_sill(&planet);
    if past(Act::Window, ev::KNOCK) {
        placed.write(SfxAt::new(Sfx::Pane, sill));
    }
    if past(Act::Window, ev::SASH.0 - 0.06) {
        placed.write(SfxAt::new(Sfx::SashUp, sill));
    }
    if past(Act::Lies, 1.25) {
        // down, and out goes what he has been holding since the Moon
        let of = e.bed.map_or(at.translation, |(d, _)| planet.surface_point(d));
        placed.write(SfxAt { db: -2.0, ..SfxAt::new(Sfx::Sigh, of) });
    }
    if e.act == Act::Dark && was.act == Act::Lies {
        sfx.write(SfxMsg(Sfx::LastNote));
    }
}

/// The air of an evening. It is there from the first moment, so that a silence has something to be
/// silent in; it holds its breath with everybody else.
fn air(desk: Res<Desk>, run: Res<RunState>, going: crate::foley::Going, mut told: Local<f32>) {
    let e = &run.evening;
    let want = match e.act {
        _ if run.stage != crate::content::journey::HOME || run.between.is_some() || !going.live() => 0.0,
        Act::Window => 0.55,
        Act::Lies => 1.0 - 0.72 * ev::smooth(ev::TUNE - 1.5, ev::TUNE + 6.0, e.t) - 0.28 * ev::smooth(ev::LOOKS, ev::STEPS, e.t),
        Act::Dark if e.t < ev::RISE.0 - 1.4 => 0.0,
        Act::Dark => 0.5 * (1.0 - ev::smooth(ev::RISE.0 + 3.0, ev::RISE.1, e.t)),
        Act::Over => 0.0,
        _ => 1.0,
    };
    // a doorbell is heard by itself, here too
    let want = if run.rung.is_some() { 0.0 } else { want };
    if (want - *told).abs() > 0.03 || (want == 0.0) != (*told == 0.0) {
        *told = want;
        desk.say(Cmd::Hold(Hold::Meadow, want, 1.0));
    }
}

/// Is everything said once, in the right order, and is each of them done before the next begins?
/// And can the one who is in a hurry never hear two at once?
pub fn self_check() -> Result<(), String> {
    for act in [Act::Window, Act::Lies] {
        let mut told = Vec::new();
        let mut was = Evening { act: Act::Walk, t: 40.0, ..default() };
        for i in 0..(80 * 60) {
            let now = Evening { act, t: i as f32 / 60.0, ..default() };
            told.extend(due(&was, &now));
            was = now;
        }
        let want: Vec<&str> = LINES.iter().filter(|l| l.0 == act).map(|l| l.2).collect();
        if told != want {
            return Err(format!("Home, {act:?}: she says {told:?}"));
        }
        // (a clock that is put on by the host leaves out what it has passed)
        let skipped = due(&Evening { act, t: 1.6, ..default() }, &Evening { act, t: 28.2, ..default() });
        if act == Act::Window && skipped.is_some() {
            return Err(format!("Home: somebody goes on, and hears {skipped:?}"));
        }
    }
    for w in LINES.windows(2).filter(|w| w[0].0 == w[1].0) {
        let long = crate::voice::how_long(w[0].2).ok_or_else(|| format!("Home: nobody has written {:?}", w[0].2))?;
        if w[0].1 + long > w[1].1 {
            return Err(format!("Home: {:?} takes {long:.1} s, and {:?} begins {:.1} s after it", w[0].2, w[1].2, w[1].1 - w[0].1));
        }
    }
    for id in ["home_another", "home_call_1", "home_call_2", "home_call_3", "home_call_4", "home_door_1", "home_door_2"] {
        crate::voice::how_long(id).ok_or_else(|| format!("Home: nobody has written {id:?}"))?;
    }
    Ok(())
}
