//! The conductor. He watches the run and tells the band what the moment needs: which world's
//! score is on, how close the horde is, that a boss is up, that The Static has come, that
//! somebody is behind a panel or down to his last health. What any of that SOUNDS like is not
//! his business: the scores are in `score.rs`, the stems and the tape in `mixer.rs`.
//!
//! He goes by the state of the run and not by messages, so a host, a joiner and a solo player
//! hear the same thing from the same code: a boss that arrives or has been felled is a flag that
//! flips in `RunState`, and a joiner adopts those flags from the host. (The blow that fells it is
//! heard with all the others, in `audio::hear_the_fallen`.)
//!
//! A new world needs one new row, in `world_tune`.

use crate::audio::{Desk, Rack};
use crate::content::enemies::BossKind;
use crate::content::planets::PlanetKind;
use crate::enemies::{Boss, Enemy};
use crate::farewell::HOLD;
use crate::garden::evening::{self, Act, Evening};
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue, Mood};
use crate::neighbours::noise::Nerves;
use crate::passage::Part;
use crate::player::{LocalPlayer, Player};
use crate::run::{PlayerState, RunPhase, RunResult, RunState};
use crate::save::MetaSave;
use crate::score::Tune;
use crate::sfx::Hold;
use crate::AppState;
use bevy::prelude::*;

/// Which score a world plays. (`Tune::Home` waits here for the level at the end of the road.)
pub fn world_tune(world: PlanetKind) -> Tune {
    match world {
        PlanetKind::Moon => Tune::Moon,
        PlanetKind::Mars => Tune::Mars,
        PlanetKind::DarkMoon => Tune::DarkMoon,
        PlanetKind::Pebble => Tune::Pebble,
        PlanetKind::Brrrr9 => Tune::Brrrr9,
        PlanetKind::Home => Tune::Home,
        PlanetKind::Camp => Tune::Camp,
    }
}

/// What its boss is played on with, if that was recorded; if not, the world's own score has a
/// part for him (`Song::has_boss`). `boss_of` and this must agree about who he is.
pub fn boss_tune(world: PlanetKind) -> Option<Tune> {
    Some([Tune::Worm, Tune::Judge][boss_of(world)? as usize]).filter(|t| t.exists())
}

/// Which family of a boss's sounds is his: the Craterpillar's, or the Judge's. The Cosmonaut has
/// none: nobody announces him, and nobody strikes him down.
pub fn boss_of(world: PlanetKind) -> Option<u8> {
    match crate::content::journey::fight(world)?.boss {
        BossKind::Craterpillar => Some(0),
        BossKind::Anubot => Some(1),
        _ => None,
    }
}

/// Seconds between the band falling silent and the first bar with him in it: time enough to hear
/// that something is walking.
const FOOTSTEPS: f32 = 5.0;

/// Arc metres within which a foe is at your throat, and how many of them make a horde of it.
const CLOSE: f32 = 15.0;
const CLOSE_FULL: f32 = 26.0;
/// Foes on the whole planet that do the same by their number alone.
const FOES_FULL: f32 = 260.0;

/// One look at the game: everything the conductor goes by, and nothing else, so `self_check`
/// can play him a whole evening in a loop.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    /// The world underfoot and how many came before it; none on the menus and the results.
    world: Option<(PlanetKind, usize)>,
    /// Its score has been recorded.
    ready: bool,
    phase: RunPhase,
    ending: Option<RunResult>,
    boss: bool,
    felled: bool,
    /// Everything on the planet has stopped (`bosses::Hush`).
    hushed: bool,
    /// Somebody has rung at the door, and nobody has come yet (`door::Rung`).
    bell: bool,
    /// They have gone through it: how far they are, and what is on the other side (`passage`).
    through: Option<(Part, PlanetKind)>,
    /// Seconds The Static has been here.
    haunted: Option<f32>,
    foes: usize,
    close: usize,
    /// His health, 0..1.
    hp: f32,
    /// He is a turtle shell with a light on it, and his friends fight on.
    /// A librarian is near; so is a gnome (`neighbours::noise`).
    nerves: Nerves,
    down: bool,
    /// The Shady Guy has opened his coat.
    shopping: bool,
    /// The sky does something, and this is how quiet it wants to have it (`events::Event::still`).
    still: f32,
    /// How far it is with the evening, for somebody who is Home (`garden`); and whether he has ever
    /// been.
    evening: Option<Evening>,
    been: bool,
}

/// The music of the last level, which is a music box, and before that nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Garden {
    #[default]
    Quiet,
    /// One finger, all of it but the last note; or, for somebody who has heard it, only its end.
    Box,
    Dark,
    /// The way back up, with everybody there is.
    Everybody,
}

impl Garden {
    fn wants(e: &Evening) -> Garden {
        match e.act {
            Act::Lies if e.t >= evening::TUNE => Garden::Box,
            Act::Dark if e.t < evening::RISE.0 => Garden::Dark,
            Act::Dark | Act::Over => Garden::Everybody,
            _ => Garden::Quiet,
        }
    }
}

#[derive(Default)]
pub struct Conductor {
    was: Option<Scene>,
    mood: Mood,
    told: Mood,
    /// Things to be said later, and in how many seconds.
    later: Vec<(f32, Cmd)>,
    /// He died, and has not been anywhere since.
    died: bool,
    /// The tape has been stopped for the end of this run.
    stopped: bool,
    /// How fast The Static breathes; nothing while it is not here.
    breath: f32,
    /// ...and how loudly, which is also how loudly he does where there is nothing else to hear.
    aloud: f32,
    shopping: bool,
    /// Bosses met, so that two in a row do not make the same entrance.
    met: u8,
    /// The band put its instruments down for a doorbell, and has not picked them up again.
    listening: bool,
    /// What is being played at Home itself (`garden::evening`): there nobody plays until the end.
    garden: Garden,
}

impl Conductor {
    /// What is played on the menus.
    fn front(&self) -> Tune {
        // (whoever has been Home knows how it ends)
        if self.was.is_some_and(|w| w.been) { Tune::Home } else { Tune::Title }
    }

    /// Another frame at Home. The last note of it is not the band's (`garden::says`).
    fn garden(&mut self, e: &Evening, say: &mut dyn FnMut(Cmd)) {
        let wants = Garden::wants(e);
        if wants == self.garden {
            return;
        }
        self.garden = wants;
        self.later.clear();
        say(match wants {
            Garden::Quiet => Cmd::Song(None, 0.6),
            Garden::Box if e.t < evening::HURRIED - 0.5 => Cmd::Song(Some(Tune::OneFinger), 0.02),
            Garden::Box => Cmd::Song(Some(Tune::LastLine), 0.02),
            Garden::Dark => Cmd::Song(None, 0.05),
            Garden::Everybody => Cmd::Song(Some(Tune::Home), 0.8),
        });
    }

    fn watch(&mut self, now: Scene, dt: f32, say: &mut dyn FnMut(Cmd)) {
        for (left, _) in &mut self.later {
            *left -= dt;
        }
        while let Some(i) = self.later.iter().position(|(left, _)| *left <= 0.0) {
            say(self.later.remove(i).1);
        }
        let was = self.was.replace(now);
        if let (Some((PlanetKind::Home, _)), Some(e)) = (now.world, now.evening) {
            // Nobody plays here. (Whoever hangs up on it hangs up on it.)
            let here = was.is_some_and(|w| w.world == now.world && (w.phase != RunPhase::Dead || now.phase == RunPhase::Dead));
            if !here {
                self.later.clear();
                (self.garden, self.listening, self.stopped, self.died) = (Garden::Quiet, false, false, false);
                say(Cmd::Song(None, 0.6));
            }
            if now.phase != RunPhase::Dead {
                self.garden(&e, say);
            } else if was.is_some_and(|w| w.phase != RunPhase::Dead) {
                self.stop(now.ending, true, say);
            }
            self.set_mood(now, dt, say);
            return;
        }
        match (was.and_then(|w| w.world), now.world) {
            (None, None) => {
                if was.is_none() {
                    say(Cmd::Song(Some(self.front()), 0.3));
                }
            }
            (None, Some(w)) => self.set_out(w, now.ready, say),
            // (a joiner whose host starts over may be pulled from one run into the next)
            (Some(_), Some(w)) if was.is_some_and(|w| w.phase == RunPhase::Dead) && now.phase != RunPhase::Dead => self.set_out(w, now.ready, say),
            // (they came through the dark, and the page has been turned in there)
            (Some(a), Some(b)) if a != b && was.is_some_and(|w| w.through.is_some()) => self.mood = Mood::default(),
            (Some(a), Some(b)) if a != b => {
                // one planet nearer
                self.turn_the_page(Sfx::Complete, world_tune(b.0), 4.1, say);
            }
            (Some(_), Some(_)) => {
                if let Some(w) = was {
                    self.follow(w, now, say);
                }
            }
            // (the credits go on with what they began with)
            (Some((PlanetKind::Home, _)), None) if now.ending == Some(RunResult::Victory) => self.later.clear(),
            (Some(_), None) => {
                if now.ending == Some(RunResult::Victory) {
                    self.turn_the_page(Sfx::Complete, self.front(), 4.8, say);
                } else {
                    // (a joiner is taken straight to the results, with no last picture of his own)
                    self.stop(now.ending, false, say);
                }
                self.stopped = false;
            }
        }
        if now.shopping != self.shopping {
            self.shopping = now.shopping;
            say(Cmd::Shop(now.shopping));
        }
        self.set_mood(now, dt, say);
    }

    /// A run begins.
    fn set_out(&mut self, (world, _): (PlanetKind, usize), ready: bool, say: &mut dyn FnMut(Cmd)) {
        self.later.clear();
        self.stopped = false;
        self.mood = Mood::default();
        let died = std::mem::take(&mut self.died);
        if !ready && !died {
            // A quick thumb on a slow machine: this world's band is still in the studio. The music
            // box plays him in until they come out, or he would land in silence and stay there
            say(Cmd::Song(Some(world_tune(world)), 0.6));
            return;
        }
        say(Cmd::Song(None, 0.6));
        let song = Cmd::Song(Some(world_tune(world)), 0.3);
        if died {
            // The Static does not kill him, it rewinds him, and this is the tape running back
            say(Cmd::Play(Cue::new(Sfx::Rewind)));
            self.later.push((1.9, song));
        } else {
            self.later.push((0.45, song));
        }
    }

    /// The end of a page: the band stops, a sting, and then the next score.
    fn turn_the_page(&mut self, sting: Sfx, next: Tune, rest: f32, say: &mut dyn FnMut(Cmd)) {
        self.later.clear();
        self.mood = Mood::default();
        say(Cmd::Song(None, 0.4));
        say(Cmd::Play(Cue::new(sting)));
        self.later.push((rest, Cmd::Song(Some(next), 0.3)));
    }

    /// The run is over and he did not get there: something takes hold of the tape. If there is a
    /// last picture (`farewell`) this is its sound: he gets what he has been giving everybody
    /// else, one good bonk, and goes over the horizon, and where he was there is a twinkle.
    /// The twinkle is the first note.
    fn stop(&mut self, ending: Option<RunResult>, picture: bool, say: &mut dyn FnMut(Cmd)) {
        if std::mem::replace(&mut self.stopped, true) {
            return;
        }
        self.later.clear();
        let died = ending == Some(RunResult::Death);
        say(Cmd::TapeStop(if died { 1.25 } else { 0.7 }));
        if picture {
            say(Cmd::Play(Cue { db: 4.0, pitch: -6.0, ..Cue::new(Sfx::Bonk) }));
            say(Cmd::Play(Cue { db: 9.0, pitch: -4.0, late: HOLD, ..Cue::new(Sfx::Whoosh) }));
            // (all this time he has been wondering what they shout about)
            say(Cmd::Play(Cue { db: 2.0, pitch: -1.0, late: HOLD + 0.05, ..Cue::new(Sfx::Whoa) }));
        }
        let star = HOLD + crate::config::ORBIT_TWINKLE_AT;
        if died {
            self.died = true;
            say(Cmd::Play(Cue { late: star, ..Cue::new(Sfx::Death) }));
            self.later.push((7.4, Cmd::Song(Some(self.front()), 0.3)));
        } else {
            // nobody died: he went home by the menu, or the host did
            if picture {
                say(Cmd::Play(Cue { db: 6.0, late: star, ..Cue::new(Sfx::Twinkle) }));
            }
            self.later.push((if picture { 2.6 } else { 1.8 }, Cmd::Song(Some(self.front()), 0.3)));
        }
    }

    /// Another frame on the same world.
    fn follow(&mut self, w: Scene, now: Scene, say: &mut dyn FnMut(Cmd)) {
        // Through the door: the band is on this side of it. The sting belongs to the chart, to the
        // stretch of road he has behind him, and the next band waits until he is down
        if now.through.is_some() && w.through.is_none() {
            self.later.clear();
            self.listening = false;
            say(Cmd::Song(None, 0.9));
        }
        if let Some((Part::Chart, next)) = now.through.filter(|_| w.through.is_none_or(|t| t.0 != Part::Chart)) {
            if now.world.is_some_and(|(k, _)| crate::content::journey::fight(k).is_some()) {
                self.turn_the_page(Sfx::Complete, world_tune(next), 4.1, say);
                if next == PlanetKind::Home {
                    // (and there they put down their instruments)
                    self.later.clear();
                }
            } else {
                self.later.push((1.9, Cmd::Song(Some(world_tune(next)), 0.3)));
            }
        }
        if now.phase == RunPhase::Dead && w.phase != RunPhase::Dead {
            self.stop(now.ending, true, say);
        }
        if let Some((world, _)) = now.world {
            let (of, theirs) = (boss_of(world), boss_tune(world));
            // The second note of a doorbell is heard by itself, on every planet there is. Whoever is
            // coming brings his own music; and if nobody is, they go on with theirs
            if now.bell && !w.bell {
                self.listening = true;
                self.later.retain(|(_, c)| !matches!(c, Cmd::Song(..)));
                say(Cmd::Song(None, 0.30));
            } else if self.listening && !now.bell && w.bell {
                self.later.push((1.2, Cmd::Song(Some(world_tune(world)), 1.4)));
            }
            if now.boss && !w.boss && std::mem::take(&mut self.listening) {
                self.later.retain(|(_, c)| !matches!(c, Cmd::Song(..)));
                if of.is_some() && theirs.is_none() {
                    self.later.push((FOOTSTEPS, Cmd::Song(Some(world_tune(world)), 0.6)));
                }
            }
            if now.boss && !w.boss && !now.felled && of.is_none() {
                say(Cmd::Song(None, 0.9));
                self.later.push((FOOTSTEPS, Cmd::Song(Some(world_tune(world)), 0.6)));
            }
            if let Some(of) = of.filter(|_| now.boss && !w.boss && !now.felled) {
                self.met = self.met.wrapping_add(1);
                let name = crate::sfx::shelf(Sfx::BossArrive)[of as usize];
                let take = self.met as usize % crate::bank::bank().count(name).max(1);
                say(Cmd::Play(Cue { of, take: Some(take as u8), ..Cue::new(Sfx::BossArrive) }));
                if let Some(t) = theirs {
                    // The band stops dead, because something is coming up. Theirs begins on the
                    // stroke with which it is there
                    let hit = crate::bank::bank().label(name, take).and_then(|l| l.hit_at).unwrap_or(2.0);
                    say(Cmd::Song(None, 0.5));
                    self.later.push((hit, Cmd::Song(Some(t), 0.05)));
                }
            }
            if now.felled && !w.felled {
                // (the blow itself is `audio::hear_the_fallen`'s.) Their music stops with them, and
                // for as long as it takes to become a star there is none
                if theirs.is_some() {
                    self.later.retain(|(_, c)| !matches!(c, Cmd::Song(..)));
                    say(Cmd::Song(None, 0.12));
                }
                if theirs.is_some() || of.is_none() {
                    self.later.push((4.4, Cmd::Song(Some(world_tune(world)), 0.3)));
                }
            }
        }
        // everything has stopped: so do they, and what they had in mind
        if now.hushed && !w.hushed {
            self.later.retain(|(_, c)| !matches!(c, Cmd::Song(..)));
            say(Cmd::Song(None, 1.6));
        }
        if now.haunted.is_some() && w.haunted.is_none() {
            say(Cmd::Play(Cue::new(Sfx::StaticRise)));
        }
    }

    fn set_mood(&mut self, now: Scene, dt: f32, say: &mut dyn FnMut(Cmd)) {
        let mut want = Mood::default();
        let playing = now.world.is_some() && now.phase != RunPhase::Dead;
        if playing {
            let ramp = |x: f32, a: f32, b: f32| ((x - a) / (b - a)).clamp(0.0, 1.0);
            let crowd = 0.45 * ramp(now.foes as f32, 20.0, FOES_FULL) + 0.75 * ramp(now.close as f32, 3.0, CLOSE_FULL);
            // the heat comes on quickly and leaves slowly, or a player who dances in and out
            // of the horde would hear a door opening and closing
            let (heat, dt) = (crowd.min(1.0), dt.min(0.1));
            let still = !matches!(now.phase, RunPhase::Playing);
            let rate = if still { 0.0 } else if heat > self.mood.heat { 1.0 / 1.4 } else { 1.0 / 7.0 };
            want.heat = self.mood.heat + (heat - self.mood.heat) * (rate * dt).min(1.0);
            want.boss = now.boss && !now.felled && !now.hushed;
            want.hush = match now.phase {
                RunPhase::Paused => 1.0,
                RunPhase::LevelUp | RunPhase::Modal => 0.7,
                _ if now.down => 0.55,
                _ => 0.0,
            };
            // Whose heart is it? The Static's quickens for as long as you stay. Yours only
            // makes itself heard when there is not much left of you.
            if let Some(secs) = now.haunted.filter(|_| !now.hushed) {
                want.sour = 1.0;
                want.pulse = 64.0 + 58.0 * ramp(secs, 0.0, 150.0);
                want.fear = 0.55 + 0.4 * ramp(secs, 0.0, 100.0);
            }
            let faint = if now.down || now.hushed { 0.0 } else { 1.0 - ramp(now.hp, 0.12, 0.34) };
            if faint > 0.0 {
                want.pulse = want.pulse.max(92.0 + 34.0 * faint);
                want.fear = want.fear.max(0.4 + 0.5 * faint);
            } else if now.down {
                want.pulse = 46.0;
                want.fear = 0.6;
            }
            want.still = now.still;
        }
        // (and the gnomes make no sound at all: what one hears is oneself, knowing)
        let Nerves { library, watched } = if playing { now.nerves } else { Nerves::default() };
        want.library = library;
        if library.max(watched) > 0.05 && !now.down {
            want.pulse = want.pulse.max(56.0 + 8.0 * library + 58.0 * watched);
            want.fear = want.fear.max(0.42 * library).max(0.78 * watched);
        }
        if (library - self.told.library).abs() > 0.02 || (library > 0.0) != (self.told.library > 0.0) {
            self.told = want;
            say(Cmd::Mood(want));
        }
        self.mood = want;
        let far = (want.heat - self.told.heat).abs() > 0.01 || (want.pulse - self.told.pulse).abs() > 0.5 || (want.fear - self.told.fear).abs() > 0.02 || (want.still - self.told.still).abs() > 0.02;
        if far || (want.boss, want.sour, want.hush, want.fear > 0.0, want.still > 0.0) != (self.told.boss, self.told.sour, self.told.hush, self.told.fear > 0.0, self.told.still > 0.0) {
            self.told = want;
            say(Cmd::Mood(want));
        }
        // the radio and the breathing are The Static's own, and go when it goes. It gets
        // excited, too
        let haunted = want.sour > 0.0;
        let breath = if haunted { 0.94 + (want.pulse - 64.0).max(0.0) * 0.007 } else { 0.0 };
        let aloud = if haunted { 1.0 } else { 0.85 * want.library };
        if haunted != (self.breath > 0.0) || (breath - self.breath).abs() > 0.03 || (aloud - self.aloud).abs() > 0.05 || (aloud > 0.0) != (self.aloud > 0.0) {
            (self.breath, self.aloud) = (breath, aloud);
            say(Cmd::Hold(Hold::Radio, if haunted { 1.0 } else { 0.0 }, 1.0));
            say(Cmd::Hold(Hold::Breath, aloud, breath.max(0.94)));
        }
    }
}

/// Once a frame: look, and pass on what changed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn conduct(
    (desk, rack): (Res<Desk>, Res<Rack>),
    // the wall clock: a hitstop must not hold up the band
    time: Res<Time<Real>>,
    state: Option<Res<State<AppState>>>,
    phase: Res<RunPhase>,
    (run, save, nerves): (Option<Res<RunState>>, Option<Res<MetaSave>>, Option<Res<Nerves>>),
    me: Query<(&Player, &PlayerState), With<LocalPlayer>>,
    // the horde, not the scenery: pots share `Enemy` but never chase anyone (L16)
    foes: Query<&Enemy, (Without<crate::interact::Pot>, Without<Boss>)>,
    (shop, hush): (Option<Res<crate::interact::ShopPanel>>, Option<Res<crate::bosses::Hush>>),
    sky: Option<Res<crate::events::Event>>,
    mut conductor: Local<Conductor>,
    mut levels: Local<Option<[f32; 4]>>,
    mut logged: Local<Option<Tune>>,
) {
    let (Some(state), Some(run), Some(save)) = (state, run, save) else { return };
    let set = [save.volume, save.music_volume, save.sfx_volume, save.voice_volume];
    if *levels != Some(set) {
        *levels = Some(set);
        desk.say(Cmd::Levels(set));
    }
    let in_run = *state.get() == AppState::InRun;
    let sheet = me.single().ok();
    let near = sheet.map(|(p, _)| (p.dir, (CLOSE / run.planet().def().radius).cos()));
    let world = in_run.then(|| (run.planet(), run.stage));
    let now = Scene {
        world,
        ready: world.is_some_and(|(w, _)| rack.has(world_tune(w))),
        phase: *phase,
        ending: run.result,
        boss: run.boss_spawned,
        felled: run.boss_dead,
        hushed: in_run && hush.is_some_and(|h| h.0),
        bell: in_run && run.rung.is_some_and(|r| !r.answered()),
        through: run.between.filter(|_| in_run).map(|b| (b.part(), crate::content::journey::stop(b.to as usize).world)),
        haunted: run.static_active.then_some(run.static_timer),
        foes: if in_run { foes.iter().len() } else { 0 },
        close: near.filter(|_| in_run).map_or(0, |(dir, edge)| foes.iter().filter(|e| e.dir.dot(dir) > edge).count()),
        hp: sheet.map_or(1.0, |(_, ps)| ps.hp / ps.stats.max_hp.max(1.0)),
        nerves: nerves.filter(|_| in_run).map_or(Nerves::default(), |n| *n),
        down: sheet.is_some_and(|(_, ps)| ps.dead),
        shopping: in_run && shop.is_some_and(|s| s.open),
        still: sky.map_or(0.0, |s| s.still()),
        evening: world.filter(|w| w.0 == PlanetKind::Home).map(|_| run.evening),
        been: save.home.times > 0,
    };
    let mut on = *logged;
    conductor.watch(now, time.delta_secs(), &mut |cmd| {
        if let Cmd::Song(Some(t), _) = cmd {
            on = Some(t);
        }
        desk.say(cmd);
    });
    if on != *logged {
        *logged = on;
        if let Some(t) = on {
            info!("MUSIC {t:?}");
            crate::playlog::line(format!("MUSIC {t:?}"));
        }
    }
}

/// Headless self-check: an evening with the conductor. Every world has a score of its own, the
/// right one is on at the right time, and nothing said for later turns up in the wrong place.
pub fn self_check() -> Result<(), String> {
    let tunes: Vec<Tune> = PlanetKind::ALL.iter().map(|p| world_tune(*p)).collect();
    if (1..tunes.len()).any(|i| tunes[..i].contains(&tunes[i])) || tunes.contains(&Tune::Title) {
        return Err(format!("the worlds must not share a score, or play the title's: {tunes:?}"));
    }
    let menu = Scene {
        world: None,
        ready: true,
        phase: RunPhase::Playing,
        ending: None,
        boss: false,
        felled: false,
        hushed: false,
        bell: false,
        through: None,
        haunted: None,
        foes: 0,
        close: 0,
        hp: 1.0,
        nerves: Nerves::default(),
        down: false,
        shopping: false,
        still: 0.0,
        evening: None,
        been: false,
    };
    let mut c = Conductor::default();
    // the songs and stings of a stretch of the evening, in order
    let mut sit = |scene: Scene, secs: f32| {
        let mut heard = Vec::new();
        for _ in 0..(secs * 60.0) as u32 {
            c.watch(scene, 1.0 / 60.0, &mut |cmd| match cmd {
                Cmd::Song(t, _) => heard.push(t.map_or("-".into(), |t| format!("{t:?}"))),
                Cmd::Play(cue) => heard.push(format!("{:?}", cue.sfx)),
                Cmd::TapeStop(_) => heard.push("stop".into()),
                _ => {}
            });
        }
        (heard.join(" "), c.mood)
    };
    let moon = Scene { world: Some((PlanetKind::Moon, 0)), foes: 60, close: 8, ..menu };
    let mars = Scene { world: Some((PlanetKind::Mars, 1)), ..moon };
    let fight = Scene { boss: true, foes: 300, close: 40, ..moon };
    let after = Scene { felled: true, ..fight };
    let haunted = Scene { haunted: Some(5.0), hp: 0.2, ..mars };
    let library = Scene { nerves: Nerves { library: 1.0, watched: 0.0 }, ..mars };
    let garden = Scene { nerves: Nerves { library: 0.0, watched: 0.8 }, ..mars };
    let dead = Scene { phase: RunPhase::Dead, ending: Some(RunResult::Death), ..haunted };
    let walks = Scene { world: Some((PlanetKind::DarkMoon, 2)), ..fight };
    let results = Scene { ending: Some(RunResult::Death), ..menu };
    // (a boss whose own music was recorded stops the band and brings it)
    let (comes, goes) = if boss_tune(PlanetKind::Moon).is_some() { ("BossArrive - Worm", "- Moon") } else { ("BossArrive", "") };
    let lawn = |act: Act, t: f32| Scene { world: Some((PlanetKind::Home, 5)), evening: Some(Evening { act, t, ..Evening::default() }), foes: 0, close: 0, ..moon };
    let evening = [
        ("the title", menu, 3.0, "Title"),
        ("a run", moon, 4.0, "- Moon"),
        ("the boss", fight, 9.0, comes),
        ("its end", after, 6.0, goes),
        ("a card", Scene { phase: RunPhase::LevelUp, ..after }, 1.0, ""),
        ("the door", Scene { through: Some((Part::Leaving, PlanetKind::Mars)), ..after }, 1.7, "-"),
        ("the road", Scene { through: Some((Part::Chart, PlanetKind::Mars)), ..after }, 1.5, "- Complete"),
        ("the next world", mars, 6.0, "Mars"),
        ("a library", library, 2.0, ""),
        ("a garden at night", garden, 2.0, ""),
        ("and out of it", mars, 2.0, ""),
        ("The Static", haunted, 3.0, "StaticRise"),
        ("a death", dead, 1.6, "stop Bonk Whoosh Whoa Death"),
        ("the results", results, 9.0, "Title"),
        ("again", moon, 4.0, "- Rewind Moon"),
        ("a quick death", Scene { phase: RunPhase::Dead, ending: Some(RunResult::Death), ..moon }, 1.6, "stop Bonk Whoosh Whoa Death"),
        ("and straight back", moon, 12.0, "- Rewind Moon"),
        ("giving up", Scene { phase: RunPhase::Dead, ending: Some(RunResult::Abandoned), ..moon }, 1.6, "stop Bonk Whoosh Whoa Twinkle"),
        ("the menu", Scene { ending: Some(RunResult::Abandoned), ..menu }, 3.0, "Title"),
        ("a new day", mars, 3.0, "- Mars"),
        ("a host who has had enough", results, 1.0, "stop Death"),
        ("a new host", mars, 9.0, "- Rewind Mars"),
        ("home free", Scene { ending: Some(RunResult::Victory), ..menu }, 6.0, "- Complete Title"),
        ("a world nobody has rehearsed yet", Scene { ready: false, ..moon }, 3.0, "Moon"),
        ("a world that is swept away from under him", Scene { boss: false, ..walks }, 6.0, "- Complete DarkMoon"),
        ("the bell", Scene { boss: false, bell: true, ..walks }, 2.7, "-"),
        ("and nobody comes", Scene { boss: false, ..walks }, 3.0, "DarkMoon"),
        ("the bell again", Scene { boss: false, bell: true, ..walks }, 2.7, "-"),
        ("somebody walking", walks, 9.0, "- DarkMoon"),
        ("The Static, at his heels", Scene { haunted: Some(5.0), ..walks }, 3.0, "StaticRise"),
        ("somebody waiting", Scene { hushed: true, haunted: Some(9.0), ..walks }, 40.0, "-"),
        ("nobody there", Scene { felled: true, ..walks }, 9.0, "DarkMoon"),
        // and the last world there is, where nobody plays a note until he comes over the grass
        ("the last road", Scene { felled: true, through: Some((Part::Chart, PlanetKind::Home)), ..walks }, 9.0, "- - Complete"),
        ("Home", lawn(Act::Walk, 5.0), 20.0, "-"),
        ("the window", lawn(Act::Window, 14.0), 20.0, ""),
        ("in the grass", lawn(Act::Lies, 5.0), 9.0, ""),
        ("one finger", lawn(Act::Lies, evening::TUNE), 9.0, "OneFinger"),
        ("the last note, which is not theirs", lawn(Act::Dark, 0.1), 3.0, "-"),
        ("all of it", lawn(Act::Dark, evening::RISE.0), 3.0, "Home"),
        ("the credits", Scene { ending: Some(RunResult::Victory), been: true, ..menu }, 9.0, ""),
        ("Home again", lawn(Act::Walk, 1.0), 1.0, "-"),
        ("for somebody who knows it", lawn(Act::Lies, evening::HURRIED), 1.0, "LastLine"),
        ("a new day after it", Scene { been: true, ..moon }, 5.0, "- Complete Moon"),
        ("and a death", Scene { been: true, phase: RunPhase::Dead, ending: Some(RunResult::Death), ..moon }, 1.6, "stop Bonk Whoosh Whoa Death"),
        ("the results, on the hill", Scene { been: true, ..results }, 9.0, "Home"),
    ];
    for (what, scene, secs, want) in evening {
        let (heard, mood) = sit(scene, secs);
        if heard != want {
            return Err(format!("music, at {what}: heard '{heard}', expected '{want}'"));
        }
        let ok = match what {
            "the title" | "a death" | "the results" => mood == Mood::default(),
            "the boss" => mood.boss && mood.heat > 0.9,
            "its end" => !mood.boss && mood.heat > 0.5,
            "a card" => mood.hush > 0.5,
            "a library" => mood.library == 1.0 && mood.fear > 0.3 && mood.sour == 0.0,
            "a garden at night" => mood.library == 0.0 && mood.fear > 0.5 && mood.pulse > 80.0,
            "and out of it" => mood.library == 0.0 && mood.fear == 0.0,
            "The Static" => mood.sour == 1.0 && mood.fear > 0.5 && mood.pulse > 60.0,
            "somebody walking" => mood.boss,
            "somebody waiting" => !mood.boss && mood.sour == 0.0 && mood.pulse == 0.0,
            _ => true,
        };
        if !ok {
            return Err(format!("music, at {what}: the mood is {mood:?}"));
        }
    }
    Ok(())
}
