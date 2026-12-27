//! HOME. Three minutes in which nobody fights, and everything the game has been about
//! (`docs/ACT_THREE.md` §7). One small white house round a front door he has been through five times,
//! somebody in it who has been a voice until now, and somebody else who is on his way back with a
//! strawberry.
//!
//! `evening` is the order of things: a clock and what follows from it, the same on every machine.
//! This file is the rules: who may do what, when (`turn`, the host's), and what his legs do
//! meanwhile (`manners`, on every machine that moves a body, with the same numbers). `place` is the
//! house and what stands round it, `dot` is she, `him` is he, `look` puts them there and `lens`
//! stands where one ought to look from; `glass` takes the stickers off; `says` has the lines and
//! the bird. What comes after the last note is `credits` and `after`. What is kept of it is `memory`.
//!
//! Nobody can hurry it for anybody else: what somebody has seen before he can ask to pass over, and
//! it is passed over when everybody who is there has asked.

pub mod breeze;
pub mod after;
pub mod credits;
pub mod dot;
pub mod evening;
pub mod film;
pub mod glass;
pub mod him;
pub mod lens;
pub mod look;
pub mod memory;
pub mod names;
pub mod place;
pub mod postcards;
pub mod remarks;
pub mod says;
pub mod words;

use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::interact::{InteractPrompt, Thing, Use};
use crate::input::Act as Hand;
use crate::player::{InputIntent, LocalPlayer, Player, PlayerId};
use crate::planet::{CurrentPlanet, PropColliders};
use crate::run::{PlayerState, RunState};
use crate::save::MetaSave;
use crate::{door, net, sphere, AppState};
use bevy::prelude::*;
use evening::{bit, Act, Evening, Him};

/// What a hand can do here: put on the sill, lie down, ask to go on; and somebody says that he has
/// been here before. (As things: `interact::Use`.)
pub const PEER: Thing = Thing(40);
pub const LIE: Thing = Thing(41);
pub const ON: Thing = Thing(42);
pub const BEEN: Thing = Thing(43);

/// How fast one walks here (m/s): nobody runs in a garden.
pub const STROLL: f32 = 2.7;
/// Where one stands to look in at the window, in the door's frame, and how near that has to be.
/// (Left of its middle: the other half is for whoever looks over his shoulder.)
pub const AT_THE_WINDOW: Vec3 = Vec3::new(place::WINDOW.x - 0.46, 0.0, 0.62);
const REACH: f32 = 1.9;
/// Where the oak is, in the door's frame (`worlds::home::stands` puts it there).
pub const OAK: (f32, f32) = (-6.7, 1.6);
/// Whoever has been here before need not look in: he has set out already, this long after they came.
const KNOWS_THE_WAY: f32 = 11.0;
/// And nobody has to find the window (s).
const LOST: f32 = 150.0;

/// Who is who, on this machine. (A joiner's own body is number nought on his machine, whatever he is
/// to the others: `net::AssignPlayerId`.)
#[derive(bevy::ecs::system::SystemParam)]
pub struct Names<'w> {
    mine: Option<Res<'w, net::MyPlayerId>>,
    role: Option<Res<'w, net::NetRole>>,
}

impl Names<'_> {
    pub fn of(&self, id: &PlayerId, own: bool) -> u8 {
        let joined = own && self.role.as_ref().is_some_and(|r| **r == net::NetRole::Client);
        if joined { self.mine.as_ref().and_then(|m| m.0).unwrap_or(u8::MAX) } else { id.0 }
    }
}

/// Run condition: this is Home.
pub fn at_home(run: Option<Res<RunState>>) -> bool {
    run.is_some_and(|r| r.stage == journey::HOME)
}

/// A place in the garden, in the door's own frame (x to the right of whoever stands before it, z
/// toward him): which way that is from the middle of the world.
pub fn spot(x: f32, z: f32) -> Vec3 {
    let (at, front) = (door::stands(PlanetKind::Home), door::front(PlanetKind::Home));
    let way = at.cross(front) * x + front * z;
    sphere::offset_dir(at, way.normalize_or(front), way.length(), PlanetKind::Home.def().radius)
}

/// Where the `n`th of them stands at the window: next to each other, in order of coming.
fn at_the_window(id: u8, there: u8) -> Vec3 {
    let mine = (0..evening::SQUAD as u8).filter(|i| there & bit(*i) != 0 && *i < id).count();
    // (whoever came first has the glass; the others look past him, and nobody stands before the lens)
    let x = [0.0, -0.76, 1.72, 2.40][mine.min(3)];
    spot(AT_THE_WINDOW.x + x, AT_THE_WINDOW.z + if mine > 0 { 0.16 } else { 0.0 })
}

/// The rules, for both games. (What one sees of it is `GardenPlugin`.)
pub fn rules(app: &mut App) {
    let live = || in_state(AppState::InRun).and(crate::world_live).and(resource_exists::<CurrentPlanet>).and(at_home);
    app.add_systems(
        Update,
        manners
            .after(crate::player::gather_local_input)
            .after(net::send_local_input)
            .after(net::apply_remote_input)
            .after(crate::coop::autopilot_local)
            .after(crate::coop::autopilot_peers)
            .before(crate::player::player_input)
            .run_if(live()),
    )
    .add_systems(Update, hands.after(crate::interact::interact_system).run_if(live()))
    .add_systems(Update, (turn.run_if(net::is_simulating), counts.run_if(net::is_client)).after(hands).after(crate::interact::resolve_uses).before(crate::director::stage_transition).run_if(live()))
    .add_systems(Update, memory::remembers.run_if(in_state(AppState::InRun)))
    .add_systems(OnEnter(AppState::Results), been_home.before(crate::director::bank_results));
}

/// What one sees and hears of it.
pub struct GardenPlugin;

impl Plugin for GardenPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((look::plugin, him::plugin, lens::plugin, glass::plugin, says::plugin, postcards::plugin, words::plugin, credits::plugin, after::plugin));
    }
}

/// Every machine: he has got as far as the last note, and that is remembered.
fn been_home(run: Res<RunState>, mut save: ResMut<MetaSave>) {
    if run.stage == journey::HOME && run.result == Some(crate::run::RunResult::Victory) {
        save.home.times = save.home.times.saturating_add(1);
    }
    // (and whoever has died has to wake up somewhere: `remarks`)
    if run.result == Some(crate::run::RunResult::Death) {
        save.home.asleep = true;
    }
}

/// Every machine that moves a body: he walks here. At the window he goes and stands where one sees
/// something, and in the grass he lies still. (The same on a joiner's machine for the body he
/// foresees, or he would be pulled about by his own garden.)
fn manners(time: Res<Time>, run: Res<RunState>, planet: Res<CurrentPlanet>, names: Names, mut q: Query<(&PlayerId, Has<LocalPlayer>, &mut Player, &PlayerState, &mut InputIntent)>) {
    let (e, r, dt) = (&run.evening, planet.radius, time.delta_secs());
    for (id, own, mut p, ps, mut i) in &mut q {
        let id = PlayerId(names.of(id, own));
        (i.jump, i.jump_held, i.slide, i.slide_held, i.blink) = (false, false, false, false, false);
        let top = crate::config::PLAYER_RUN_SPEED * ps.move_speed_mult() * planet.kind.def().gait.under(p.dir).top;
        let slow = (STROLL / top).min(1.0);
        let mut look = None;
        if e.at_the_window(id.0) {
            let to = at_the_window(id.0, e.there);
            let far = sphere::arc_dist(p.dir, to, r);
            let way = (to - p.dir * to.dot(p.dir)).normalize_or_zero();
            i.wish = if far > 0.06 { way * slow * (far / 0.7).clamp(0.12, 0.8) } else { Vec3::ZERO };
            look = (far < 0.9).then(|| spot(place::WINDOW.x, -2.0));
        } else if e.lies(id.0) {
            i.wish = Vec3::ZERO;
            look = match e.bed {
                Some((at, way)) if id.0 == e.first => Some(sphere::offset_dir(at, way, 3.0, r)),
                _ => e.him.map(|h| h.dir),
            };
        } else if e.closing() {
            i.wish = Vec3::ZERO;
            look = e.bed.map(|b| b.0);
        } else {
            i.wish = i.wish.clamp_length_max(slow);
            // nobody treads on anybody who is lying there, or on anybody who has come this far
            for (at, near) in e.bed.map(|b| (b.0, 1.5)).into_iter().chain(e.him.map(|h| (h.dir, 1.15))) {
                let away = -(at - p.dir * at.dot(p.dir)).normalize_or_zero();
                let far = sphere::arc_dist(p.dir, at, r);
                if far < near {
                    let into = i.wish.dot(-away).max(0.0);
                    i.wish += away * (into + slow * (near - far).min(0.6));
                }
            }
        }
        if let Some(to) = look {
            p.facing = crate::player::turn_after(p.facing, to - p.dir, p.dir, 5.0, dt);
        }
    }
}

/// What there is to do for the man at this machine, if anything.
pub fn may(e: &Evening, id: u8, at: Vec3, radius: f32, been: bool) -> Option<(Thing, &'static str)> {
    let far = |to: Vec3| sphere::arc_dist(at, to, radius);
    let window = far(spot(AT_THE_WINDOW.x, AT_THE_WINDOW.z));
    let asks = been && e.enough & bit(id) == 0;
    match e.act {
        // (the bell is as near as that: whoever stands before the door has the bell)
        Act::Walk if window < REACH && window < far(spot(0.0, 0.9)) => Some((PEER, "[use] Look in")),
        Act::Window if !e.is_there(id) && window < REACH + 0.6 && e.t < evening::EARLY => Some((PEER, "[use] Look in")),
        Act::Window if asks && e.is_there(id) && e.t > 1.6 && e.t < evening::PACKED => Some((ON, "[use] Go on")),
        Act::Comes if e.him.is_some_and(|h| far(h.dir) < evening::NEAR) => Some((LIE, "[use] Lie down")),
        Act::Lies if !e.is_there(id) && e.t < evening::STANDS - 4.0 && e.him.is_some_and(|h| far(h.dir) < evening::NEAR + 1.0) => Some((LIE, "[use] Lie down")),
        Act::Lies if asks && e.is_there(id) && e.t > 3.0 && e.t < evening::HURRIED - 4.0 => Some((ON, "[use] Go on")),
        _ => None,
    }
}

/// Run condition for `interact_system`: his hand is his own. (Where there is something else to do
/// than what stands about, that system keeps out of it, and so it does once she has come to the
/// window: nobody rings at a door when he can see who would have to open it.)
pub fn leaves_his_hand(run: Res<RunState>, save: Res<MetaSave>, planet: Option<Res<CurrentPlanet>>, names: Names, me: Query<(&Player, &PlayerId), With<LocalPlayer>>) -> bool {
    if run.stage != journey::HOME {
        return true;
    }
    let (Some(planet), Ok((p, id))) = (planet, me.single()) else { return true };
    run.evening.act == Act::Walk && may(&run.evening, names.of(id, true), p.dir, planet.radius, save.home.times > 0).is_none()
}

/// Every machine: his own hand. What comes of it the host says ([`turn`]).
#[allow(clippy::too_many_arguments)]
fn hands(
    run: Res<RunState>,
    save: Res<MetaSave>,
    acts: Res<crate::input::Acts>,
    planet: Res<CurrentPlanet>,
    names: Names,
    me: Query<(&Player, &PlayerId, &InputIntent), With<LocalPlayer>>,
    (mut prompt, mut thumb): (ResMut<InteractPrompt>, ResMut<door::Thumb>),
    mut uses: MessageWriter<Use>,
    // (which run he has said it in)
    mut said: Local<Option<u64>>,
) {
    let Ok((p, id, i)) = me.single() else { return };
    let id = PlayerId(names.of(id, true));
    let been = save.home.times > 0;
    if been && *said != Some(run.run_seed) && run.evening.t > 1.0 {
        *said = Some(run.run_seed);
        uses.write(Use { by: id.0, thing: BEEN, paid: 0 });
    }
    let can = may(&run.evening, id.0, p.dir, planet.radius, been);
    if can.is_none() && run.evening.act == Act::Walk {
        return;
    }
    thumb.0 = 0.0;
    let line = can.map(|c| c.1.to_string());
    if prompt.0 != line {
        prompt.0 = line;
    }
    if let Some((thing, _)) = can.filter(|_| acts.just(Hand::Use) || i.interact) {
        uses.write(Use { by: id.0, thing, paid: 0 });
    }
}

/// CLIENT: he counts by himself, from what he was told last.
fn counts(time: Res<Time>, mut run: ResMut<RunState>) {
    let dt = time.delta_secs();
    if dt > 0.0 && run.result.is_none() {
        run.evening.count(dt);
    }
}

/// HOST: what the evening comes to.
#[allow(clippy::too_many_arguments)]
fn turn(
    time: Res<Time>,
    mut run: ResMut<RunState>,
    planet: Res<CurrentPlanet>,
    solid: Option<Res<PropColliders>>,
    squad: Query<(&PlayerId, &Player)>,
    mut uses: MessageReader<Use>,
    mut pending: ResMut<crate::director::PendingStage>,
    // (who has been here before, and in which run he said so; whether that bell has been counted)
    mut been: Local<(u64, u8)>,
    mut rang: Local<bool>,
) {
    let (dt, r) = (time.delta_secs(), planet.radius);
    if been.0 != run.run_seed {
        *been = (run.run_seed, 0);
    }
    let all = squad.iter().fold(0, |a, (id, _)| a | bit(id.0));
    let mut e = run.evening;
    let was = e;
    if dt > 0.0 {
        e.count(dt);
    }
    // somebody has rung, and nobody comes: she has heard it by the time both notes are over
    match run.rung {
        Some(rung) if rung.ago > door::ROUND + 0.4 => {
            if !std::mem::replace(&mut *rang, true) && e.act == Act::Walk {
                e.rang = e.rang.saturating_add(1);
            }
        }
        None => *rang = false,
        _ => {}
    }
    for u in uses.read() {
        let Some((_, p)) = squad.iter().find(|(id, _)| id.0 == u.by) else { continue };
        if u.thing == BEEN {
            been.1 |= bit(u.by);
            continue;
        }
        let Some((thing, _)) = may(&e, u.by, p.dir, r, been.1 & bit(u.by) != 0).filter(|(t, _)| *t == u.thing) else { continue };
        match (thing, e.act) {
            (PEER, Act::Walk) => e = Evening { act: Act::Window, t: 0.0, there: bit(u.by), enough: 0, ..e },
            (PEER, _) | (LIE, Act::Lies) => e.there |= bit(u.by),
            (LIE, _) => {
                let Some(him) = e.him else { continue };
                let looks = (him.dir - p.dir * him.dir.dot(p.dir)).normalize_or(p.facing);
                e = Evening { act: Act::Lies, t: 0.0, there: bit(u.by), first: u.by, enough: 0, bed: Some((p.dir, looks)), from: Some(him), ..e };
            }
            (ON, _) => e.enough |= bit(u.by),
            _ => {}
        }
    }
    let agreed = all != 0 && e.enough & all == all;
    let step = |e: Evening, act: Act| Evening { act, t: 0.0, there: 0, enough: 0, ..e };
    match e.act {
        Act::Walk => {
            // whoever has been here knows that he has set out, and nobody has to find the window
            let knows = all != 0 && been.1 & all == all && e.t > KNOWS_THE_WAY && run.rung.is_none();
            if knows || e.t > LOST {
                e = step(e, Act::Comes);
            }
        }
        Act::Window => {
            if agreed && e.t < evening::PACKED {
                e.t = evening::FREE - 0.4;
            }
            if e.t > evening::FREE {
                e = step(e, Act::Comes);
            }
        }
        Act::Comes => match e.him {
            None => {
                // whichever way somebody goes, that is where he comes from
                let goes = squad.iter().max_by(|a, b| a.1.vel_t.length().total_cmp(&b.1.vel_t.length()));
                if let Some((_, p)) = goes.filter(|(_, p)| p.vel_t.length() > 1.2 && e.t > 0.9 || e.t > 7.0) {
                    let way = if p.vel_t.length() > 0.5 { p.vel_t.normalize() } else { p.facing };
                    let way = clear_way(p.dir, way, solid.as_deref(), r);
                    let dir = sphere::offset_dir(p.dir, way, evening::SETS_OUT, r);
                    e.him = Some(Him { dir, way: (p.dir - dir * p.dir.dot(dir)).normalize_or(way), steps: 0.0 });
                }
            }
            Some(him) => {
                let near = squad.iter().map(|(_, p)| p.dir).min_by(|a, b| b.dot(him.dir).total_cmp(&a.dot(him.dir)));
                let stones: Vec<(Vec3, f32)> = solid.iter().flat_map(|s| s.0.iter().map(|c| (c.dir, c.radius))).collect();
                if let Some(to) = near {
                    e.him = Some(evening::come(him, to, &stones, r, dt));
                }
            }
        },
        Act::Lies => {
            if agreed && e.t < evening::HURRIED {
                e.t = evening::HURRIED;
                e.count(0.0);
            }
            if e.t >= evening::BONK {
                e = Evening { act: Act::Dark, t: 0.0, ..e };
            }
        }
        Act::Dark => {
            if e.t > evening::OVER {
                e = Evening { act: Act::Over, t: 0.0, ..e };
                pending.0 = Some(journey::DONE);
            }
        }
        Act::Over => {}
    }
    if was.act != e.act {
        info!("HOME {:?} after {:.1} s of {:?}, there {:04b}", e.act, was.t, was.act, e.there);
    }
    run.evening = e;
}

/// The way that is nearest to `want` along which nothing large stands for the whole of it.
fn clear_way(from: Vec3, want: Vec3, solid: Option<&PropColliders>, r: f32) -> Vec3 {
    let Some(solid) = solid else { return want };
    let open = |way: Vec3| {
        (1..=12).all(|k| {
            let at = sphere::offset_dir(from, way, evening::SETS_OUT * k as f32 / 12.0, r);
            solid.0.iter().all(|c| sphere::arc_dist(c.dir, at, r) > c.radius + 0.9)
        })
    };
    (0..18).flat_map(|i| [i as f32 * 0.17, i as f32 * -0.17]).map(|a| Quat::from_axis_angle(from, a) * want).find(|w| open(*w)).unwrap_or(want)
}

pub fn self_check() -> Result<(), String> {
    evening::self_check()?;
    memory::self_check()?;
    lens::self_check()?;
    says::self_check()?;
    credits::self_check()?;
    remarks::self_check()?;
    postcards::self_check()?;
    dot::self_check()
}
