//! BETWEEN TWO WORLDS (`docs/ACT_THREE.md` §2). Somebody has gone through a door, and until they
//! all stand on the next world nobody is anywhere. First he goes in and the hole in the dark closes
//! on the round window ([`Part::Leaving`]). The next world is put up as soon as it is dark. Then,
//! still in the dark, there are two things to see:
//!
//! 1. **THE HOLE FOR THE TELEVISION** ([`Part::Shot`]), as long as [`shot_secs`] says, which is no
//!    time at all until somebody fills it. Whoever does draws when [`on_air`] says so, and has
//!    `RunState::between` to ask: `door` (the row of the road whose door it was) and `secs()`
//!    (seconds on air). How often the man at this machine has been through that door, this time
//!    included, is in his save (`save::Counters::doors`). Any key after the first second goes on.
//! 2. **THE CHART** ([`Part::Chart`]): the piece of the dashed line he has just walked, being drawn
//!    (`ui::route`), with the name of where it leads.
//!
//! The host does all of this for the squad: how far it has got is in the run's snapshot, and each
//! machine counts on from there by itself. As long as it lasts no world runs, on any machine
//! (`crate::world_live`), so nobody is bitten by what he cannot see.

use crate::content::journey;
use crate::curtain::Curtain;
use crate::director::PendingStage;
use crate::run::{RunResult, RunState};
use crate::save::MetaSave;
use crate::{net, AppState};
use bevy::prelude::*;

/// Seconds from his hand on the door to dark: he goes in, it shuts behind him, and the hole closes
/// on the window, holds a beat, and is gone (`curtain`).
pub const LEAVES: f32 = 1.7;
/// Seconds the chart is up.
pub const CHART: f32 = 1.5;
/// Nobody goes on by accident: the key that brought him here is still down.
const NOT_YET: f32 = 1.0;

/// How far they have got.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Between {
    /// The row of the road whose door it was, and the one it leads to.
    pub door: u8,
    pub to: u8,
    /// Seconds. Below nothing it is still the old world, going dark; from nothing on the new one
    /// stands, and it is the seconds of the show.
    pub t: f32,
    /// How long the hole for the television is, this time. (The host's word: he may have been
    /// through this door a hundred times, and a joiner never.)
    pub shot: f32,
}

/// What there is to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Leaving,
    Shot,
    Chart,
}

impl Between {
    pub fn part(&self) -> Part {
        match self.t {
            t if t < 0.0 => Part::Leaving,
            t if t < self.shot => Part::Shot,
            _ => Part::Chart,
        }
    }

    /// Seconds into it.
    pub fn secs(&self) -> f32 {
        match self.part() {
            Part::Leaving => self.t + LEAVES,
            Part::Shot => self.t,
            Part::Chart => self.t - self.shot,
        }
    }

    /// CLIENT: what the host says about it. His own clock stands unless it is wrong.
    pub fn told(mine: Option<Self>, (door, to, t, shot): (u8, u8, f32, f32)) -> Self {
        let new = Self { door, to, t, shot };
        mine.filter(|m| (m.door, m.to, m.shot) == (door, to, shot) && (m.t < 0.0) == (t < 0.0) && (m.t - t).abs() < 0.3).unwrap_or(new)
    }

    pub fn to_wire(self) -> (u8, u8, f32, f32) {
        (self.door, self.to, self.t, self.shot)
    }
}

/// THE HOLE FOR THE TELEVISION: how many seconds it is on, after this door, for somebody who has
/// been through it that often (this time included).
pub fn shot_secs(_door: usize, _times: u32) -> f32 {
    0.0
}

/// Run condition: it is dark, and the television is on.
#[allow(dead_code)] // (the camp's lane fills it)
pub fn on_air(run: Option<Res<RunState>>) -> bool {
    run.is_some_and(|r| r.between.is_some_and(|b| b.part() == Part::Shot))
}

/// There is something to see in the dark, so nobody has to walk through it (`curtain`'s dots, and
/// `ui::dark`). If a machine takes much longer than the show does he comes after all.
pub fn shows(run: &RunState) -> bool {
    run.between.is_some_and(|b| b.t >= 0.0 && b.t < b.shot + CHART + 2.5)
}

/// Run condition of whatever builds the next world: not before it is dark. (Where there is no
/// curtain, when it would be. And nobody goes through the dark who has won: the camera takes it
/// from there.)
pub fn dark_enough(c: Option<Res<Curtain>>, run: Res<RunState>, pending: Res<PendingStage>) -> bool {
    match pending.0 {
        Some(to) if to != journey::DONE => run.between.is_some_and(|b| b.t >= 0.0) && c.is_none_or(|c| c.is_dark()),
        _ => true,
    }
}

/// For both games, the windowed one and the headless one.
pub fn rules(app: &mut App) {
    let run = || in_state(AppState::InRun);
    app.add_systems(Update, (carry_on.run_if(net::is_simulating), count_on.run_if(not(net::is_simulating)), count_the_doors).chain().run_if(run()).before(crate::director::stage_transition));
}

/// HOST: the squad is on its way, and this is how far.
fn carry_on(
    time: Res<Time>,
    mut run: ResMut<RunState>,
    pending: Res<PendingStage>,
    save: Res<MetaSave>,
    curtain: Option<Res<Curtain>>,
    (keys, mouse): (Option<Res<ButtonInput<KeyCode>>>, Option<Res<ButtonInput<MouseButton>>>),
) {
    let asked = pending.0.filter(|to| *to != journey::DONE);
    let Some(b) = run.between else {
        if let Some(to) = asked {
            let times = save.counters.doors.get(&run.planet()).copied().unwrap_or(0) + 1;
            run.between = Some(Between { door: run.stage as u8, to: to as u8, t: -LEAVES, shot: shot_secs(run.stage, times) });
        }
        return;
    };
    // (a frame that took two seconds has built a world: that was no part of the show)
    let mut t = b.t + time.delta_secs().min(0.1);
    if asked.is_some() {
        // the old world is still standing
        t = t.min(0.0);
    }
    // "any key after the first second goes on"
    let any = keys.is_some_and(|k| k.get_just_pressed().next().is_some()) || mouse.is_some_and(|m| m.get_just_pressed().next().is_some());
    if any && b.part() == Part::Shot && t > NOT_YET {
        t = b.shot;
    }
    let ready = curtain.is_none_or(|c| c.is_ready());
    let over = t >= b.shot + CHART && ready && asked.is_none();
    run.between = (!over).then_some(Between { t, ..b });
}

/// CLIENT: ...and he counts on by himself from what he has heard last.
fn count_on(time: Res<Time>, mut run: ResMut<RunState>) {
    let dt = time.delta_secs().min(0.1);
    if let Some(b) = run.between.as_mut() {
        b.t = if b.t < 0.0 { (b.t + dt).min(-1e-3) } else { b.t + dt };
    }
}

/// Every machine: that is once more that the man who sits at it has been through that door. (The
/// last one too, which leads to no other world.)
fn count_the_doors(run: Res<RunState>, mut save: ResMut<MetaSave>, mut was: Local<(bool, bool)>) {
    let now = (run.between.is_some(), run.result == Some(RunResult::Victory));
    let before = std::mem::replace(&mut *was, now);
    let door = match run.between {
        Some(b) if !before.0 => b.door as usize,
        None if now.1 && !before.1 => run.stage,
        _ => return,
    };
    *save.counters.doors.entry(journey::stop(door).world).or_default() += 1;
    save.save();
}

/// The parts come one after the other, and a joiner's clock is the host's.
pub fn self_check() -> Result<(), String> {
    let at = |t: f32| Between { door: 1, to: 2, t, shot: 6.0 };
    let parts: Vec<(Part, f32)> = [-LEAVES, -0.1, 0.0, 5.9, 6.0, 7.0].map(|t| (at(t).part(), at(t).secs())).into();
    let want = [(Part::Leaving, 0.0), (Part::Leaving, LEAVES - 0.1), (Part::Shot, 0.0), (Part::Shot, 5.9), (Part::Chart, 0.0), (Part::Chart, 1.0)];
    if parts.iter().zip(&want).any(|(a, b)| a.0 != b.0 || (a.1 - b.1).abs() > 1e-4) {
        return Err(format!("the parts of a passage come as {parts:?}"));
    }
    if (Between { door: 1, to: 2, t: 0.0, shot: 0.0 }).part() != Part::Chart {
        return Err("an empty hole still takes time".into());
    }
    let mine = Some(at(2.0));
    if Between::told(mine, at(2.2).to_wire()) != at(2.0) || Between::told(mine, at(6.0).to_wire()) != at(6.0) || Between::told(Some(at(-0.01)), at(0.05).to_wire()) != at(0.05) {
        return Err("a joiner does not go on when the host does".into());
    }
    Ok(())
}
