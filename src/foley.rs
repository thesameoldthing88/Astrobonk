//! Foley: what things sound like when they happen somewhere. `audio.rs` is the line to the desk
//! and the body with the boots; this is everybody else. Each weapon as it goes off, each blow
//! that was drawn on the ground as it comes down, the bosses, who all have throats, and the man
//! in the suit, who has no words but is not made of wood either.
//!
//! Like everything on this side of the desk it only looks: at the shots his arm answers to
//! (`armory::WeaponFired`), at what is painted on the ground, at a boss's own state. So a joiner,
//! whose world has the pictures and not the reasons, hears what the host hears.

use crate::armory::{Arced, WeaponFired};
use crate::audio::{Desk, Ear};
use crate::bosses::{self, Began, Does, Fight, Ground, Shape, Step};
use crate::combat::Beam;
use crate::config::{GNOME_TOUCH, SKIM_BLAST_RADIUS, SPORE_RADIUS};
use crate::content::enemies::BossKind;
use crate::content::weapons::WeaponKind;
use crate::bestiary::TelegraphOwner;
use crate::enemies::{AnubotBeam, Boss, Enemy, Telegraph};
use crate::interact::Pot;
use crate::messages::{HitBy, HitMsg, NumKind, NumberMsg, Sfx, SfxAt};
use crate::mixer::{Cmd, Cue, FRONT};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player};
use crate::remote::RemoteAstronaut;
use crate::run::{PlayerState, RunPhase, RunState};
use crate::sfx::Hold;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::collections::HashMap;

/// Further off than this, in metres, a small thing is not worth mentioning.
const EARSHOT: f32 = 42.0;

/// Which of the recorded throats is whose (the order of `BossRoar`'s shelf in `sfx.rs`). Not
/// everybody has one: a telephone rings, a tube man flaps, and the Cosmonaut has not made a sound
/// since the day he got here (`bosses::noise`).
pub fn throat(kind: BossKind) -> Option<u8> {
    match kind {
        BossKind::Craterpillar => Some(0),
        BossKind::CraterpillarJr => Some(1),
        BossKind::RoverGoneWrong => Some(2),
        BossKind::Anubot => Some(3),
        _ => None,
    }
}

/// Whether the world is going on (`crate::world_live`). A world that has stopped keeps its lights
/// on and its paint on the ground, and whoever only looks at those would hold the note of a laser
/// through every hand of cards, and the Judge's through the last four notes of a run.
///
/// (And it has stopped when somebody sits there and waits, though the clock goes on for him:
/// `bosses::Hush`. Then nobody hums but the one who is waiting, who asks whether it is `live`.)
#[derive(SystemParam)]
pub struct Going<'w> {
    phase: Res<'w, RunPhase>,
    role: Res<'w, crate::net::NetRole>,
    curtain: Option<Res<'w, crate::curtain::Curtain>>,
    hush: Option<Res<'w, bosses::Hush>>,
    run: Res<'w, crate::run::RunState>,
}

impl Going<'_> {
    pub fn on(&self) -> bool {
        self.live() && bosses::loud(self.hush.as_ref().map(Res::clone))
    }

    pub(crate) fn live(&self) -> bool {
        crate::world_live(Res::clone(&self.phase), Res::clone(&self.role), self.curtain.as_ref().map(Res::clone), Res::clone(&self.run))
    }
}

/// The same thing happening all over the place in one frame. The loudest of it speaks for the
/// rest, and the rest are only how sure of itself it sounds.
#[derive(Clone, Copy)]
pub struct Several {
    cue: Cue,
    n: u32,
}

impl Several {
    fn add(list: &mut Vec<Several>, cue: Cue) {
        match list.iter_mut().find(|s| s.cue.sfx == cue.sfx) {
            Some(s) => {
                s.n += 1;
                if cue.db > s.cue.db {
                    s.cue = cue;
                }
            }
            None => list.push(Several { cue, n: 1 }),
        }
    }

    fn say(self, desk: &Desk, db: f32) {
        let more = (1.4 * (self.n as f32).log2()).min(5.0);
        desk.say(Cmd::Play(Cue { db: self.cue.db + more + db, ..self.cue }));
    }
}

/// Said by somebody who only knew that it happened, and where, and whose fault it was. (What is
/// about to hurt him is never as far away as it looks.)
pub fn play_placed(desk: Res<Desk>, ear: Ear, mut reader: MessageReader<SfxAt>, mut said: Local<Vec<Several>>) {
    for s in reader.read() {
        let (pan, away) = ear.place_by(s.by, s.pos);
        let away = if crate::sfx::row(s.sfx).rank >= FRONT { 0.5 * away } else { away };
        Several::add(&mut said, Cue { db: s.db + away, pitch: s.pitch, pan, ..Cue::new(s.sfx) });
    }
    for s in said.drain(..) {
        s.say(&desk, 0.0);
    }
}

// ---------------------------------------------------------------------------------------------
// The arsenal
// ---------------------------------------------------------------------------------------------

/// What a weapon says when it goes off: the sound, and the decibels and semitones that make it
/// this one's. What it grows into is the same voice from a bigger chest. The ones that are not
/// here speak for themselves (`arsenal.rs`), or only when they touch somebody.
fn voice(kind: WeaponKind) -> Option<(Sfx, f32, f32)> {
    use WeaponKind::*;
    Some(match kind {
        Wrench => (Sfx::Whoosh, -5.0, 3.0),
        MegaWrench => (Sfx::Whoosh, -1.5, -2.0),
        LaserPistol => (Sfx::Pew, 0.0, 0.0),
        GatlingLaser => (Sfx::Pew, 1.0, -3.0),
        RivetGun => (Sfx::Rivet, 0.0, 0.0),
        Riveter9000 => (Sfx::Rivet, 1.5, -3.0),
        Kunai => (Sfx::Thwip, 0.0, 0.0),
        BladeStorm => (Sfx::Thwip, 1.5, -3.0),
        Boomerang => (Sfx::Twang, 0.0, 0.0),
        SatelliteArray => (Sfx::Twang, 1.5, -4.0),
        RocketPod => (Sfx::Rocket, 0.0, 0.0),
        MirvPod => (Sfx::Rocket, 1.5, -3.0),
        // a saucepan's worth of supper, thrown overarm
        MeatballComet => (Sfx::Whoosh, -1.0, -4.0),
        RaguRain => (Sfx::Whoosh, 1.0, -6.0),
        RicochetDisc => (Sfx::Whoosh, -4.0, 6.0),
        Omnidisc => (Sfx::Whoosh, -2.0, 3.0),
        _ => return None,
    })
}

/// Whatever goes on and on withdraws. A gun that has been going for five seconds is part of the
/// furniture; the first shot after a rest is news. (And nobody tires of his own because a friend
/// has the same one.)
#[derive(Default)]
pub struct Worn(HashMap<(Sfx, bool), (f32, f32)>);

impl Worn {
    /// Decibels to take off this one, now.
    fn tire(&mut self, s: Sfx, his: bool, now: f32) -> f32 {
        let (last, tired) = self.0.get(&(s, his)).copied().unwrap_or((now, 0.0));
        let rested = tired * (-(now - last).max(0.0) / 1.3).exp();
        self.0.insert((s, his), (now, (rested + 0.13).min(1.0)));
        -7.0 * rested
    }
}

/// The ones that say nothing until they touch somebody, and what they say then.
fn touch(by: HitBy) -> Option<(Sfx, f32, f32)> {
    use WeaponKind::*;
    let HitBy::Weapon(kind) = by else { return None };
    Some(match kind {
        Drones => (Sfx::Drone, 0.0, 0.0),
        DroneSwarm => (Sfx::Drone, 1.0, -2.0),
        CryoVent => (Sfx::Frost, -1.0, 0.0),
        AbsoluteZero => (Sfx::Frost, 0.5, -3.0),
        YoYo => (Sfx::Yoyo, 0.0, 0.0),
        SwordYo => (Sfx::Yoyo, 1.5, -4.0),
        _ => return None,
    })
}

/// Everything his weapons, and his friends', say.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn hear_the_weapons(
    desk: Res<Desk>,
    time: Res<Time<Real>>,
    ear: Ear,
    me: Query<Entity, With<LocalPlayer>>,
    at: Query<&Transform, Or<(With<Player>, With<RemoteAstronaut>, (With<Enemy>, Without<Pot>))>>,
    (mut fired, mut arced, mut hits): (MessageReader<WeaponFired>, MessageReader<Arced>, MessageReader<HitMsg>),
    beams: Query<&Beam>,
    mut worn: Local<Worn>,
    mut held: Local<(f32, f32)>,
    mut said: Local<Vec<Several>>,
    going: Going,
) {
    let now = time.elapsed_secs();
    let me = me.iter().next();
    // his own are in his hands; a friend's are over there, and none of his business
    let place = |owner: Entity| match at.get(owner) {
        _ if Some(owner) == me => (0.0, 0.0),
        Ok(tf) => ear.place_by(Some(owner), tf.translation),
        Err(_) => (0.0, -8.0),
    };
    for &WeaponFired { owner, kind, .. } in fired.read() {
        let Some((sfx, db, pitch)) = voice(kind) else { continue };
        let (pan, away) = place(owner);
        let tired = worn.tire(sfx, Some(owner) == me, now);
        desk.say(Cmd::Play(Cue { db: db + away + tired, pitch, pan, ..Cue::new(sfx) }));
    }
    for a in arced.read() {
        // the first is the loud one, and the rest of the chain is the same spark
        let (pan, away) = a.path.get(1).map_or((0.0, 0.0), |p| ear.place(*p));
        let (db, pitch) = match a.kind {
            WeaponKind::StormCore => (2.0, -3.0),
            WeaponKind::StaticCling => (-5.0, 5.0),
            WeaponKind::FullDischarge => (-3.0, 2.0),
            _ => (0.0, 0.0),
        };
        let more = (a.path.len() as f32 / 3.0).log2().clamp(-1.0, 2.0);
        let his = Some(a.owner) == me;
        let (theirs, tired) = (if his { 0.0 } else { -4.0 }, worn.tire(Sfx::Zap, his, now));
        desk.say(Cmd::Play(Cue { db: db + more + theirs + 0.6 * away + tired, pitch, pan, ..Cue::new(Sfx::Zap) }));
    }
    for h in hits.read() {
        let Some((sfx, db, pitch)) = touch(h.by) else { continue };
        // (whoever it was may be gone already, but then the one who did it is still there)
        let spot = at.get(h.target).ok().or_else(|| h.source.and_then(|s| at.get(s).ok()));
        let (pan, away) = spot.map_or((0.0, 0.0), |tf| ear.place_by(h.source, tf.translation));
        Several::add(&mut said, Cue { db: db + away, pitch, pan, ..Cue::new(sfx) });
    }
    for s in said.drain(..) {
        s.say(&desk, worn.tire(s.cue.sfx, true, now));
    }
    // a beam is on for as long as it is on, and as there is anything for it to burn
    let mut want = (0.0f32, 1.0f32);
    let going = going.on();
    for b in beams.iter().filter(|_| going) {
        let level = if Some(b.owner) == me && !b.ghost { 1.0 } else { 0.4 };
        if level > want.0 {
            want = (level, if b.weapon == WeaponKind::DeathRay { 0.74 } else { 1.0 });
        }
    }
    say_held(&desk, Hold::Beam, want, &mut held);
}

/// The blows that came to nothing: on a shield, on something that is not to be hurt by day, or
/// past his ear. (They are read off the word that hangs there, which every machine writes itself.)
///
/// A beam on a shield is stopped eight times a second, and a joiner's machine writes the word
/// every time: it is said once, and then not again for a while.
pub fn hear_the_misses(desk: Res<Desk>, ear: Ear, time: Res<Time<Real>>, mut words: MessageReader<NumberMsg>, mut quiet: Local<[f32; 3]>) {
    let mut near = [None::<(f32, f32)>; 3];
    let now = time.elapsed_secs();
    for w in words.read() {
        let k = match w.kind {
            NumKind::Block => 0,
            NumKind::Immune => 1,
            NumKind::Dodge => 2,
            _ => continue,
        };
        let (pan, db) = ear.place(w.pos);
        if near[k].is_none_or(|n| db > n.1) {
            near[k] = Some((pan, db));
        }
    }
    for (k, (sfx, db, pitch)) in [(Sfx::Shield, 0.0, 0.0), (Sfx::Shield, -3.0, -7.0), (Sfx::Whoosh, -4.0, 6.0)].into_iter().enumerate() {
        if let Some((pan, away)) = near[k].filter(|_| now >= quiet[k]) {
            quiet[k] = now + [0.35, 0.4, 0.15][k];
            desk.say(Cmd::Play(Cue { db: db + away, pitch, pan, ..Cue::new(sfx) }));
        }
    }
}

/// A held sound is only spoken about when something about it changes.
pub(crate) fn say_held(desk: &Desk, h: Hold, want: (f32, f32), had: &mut (f32, f32)) {
    if (want.0 - had.0).abs() > 0.04 || (want.0 == 0.0) != (had.0 == 0.0) || (want.0 > 0.0 && (want.1 - had.1).abs() > 0.03) {
        *had = want;
        desk.say(Cmd::Hold(h, want.0, want.1));
    }
}

// ---------------------------------------------------------------------------------------------
// What is painted on the ground, and who painted it
// ---------------------------------------------------------------------------------------------

/// A blow that has been announced.
#[derive(Clone, Copy)]
pub struct Drawn {
    left: f32,
    dir: Vec3,
    radius: f32,
    ring: bool,
    owned: bool,
}

/// Whatever was painted on the ground comes down. A paint that is wiped off early (its owner
/// died, the world ended) does not. (What a boss brings down is `bosses::noise`'s.)
#[allow(clippy::type_complexity)]
pub fn hear_the_ground(
    desk: Res<Desk>,
    ear: Ear,
    planet: Option<Res<CurrentPlanet>>,
    drawn: Query<(Entity, &Telegraph, Has<TelegraphOwner>)>,
    going: Going,
    (mut was, mut went): (Local<HashMap<Entity, Drawn>>, Local<bool>),
) {
    // (Nothing comes down in a world that has stopped. But what stopped it may have been the last
    // one that did.)
    let going = going.on();
    let Some(planet) = planet.filter(|_| going || *went) else {
        was.clear();
        return;
    };
    *went = going;
    let say = |sfx: Sfx, db: f32, pitch: f32, pos: Vec3| {
        let (pan, away) = ear.place(pos);
        desk.say(Cmd::Play(Cue { db: db + away, pitch, pan, ..Cue::new(sfx) }));
    };
    was.retain(|e, d| {
        if drawn.contains(*e) {
            return true;
        }
        if d.left > 0.12 || d.radius <= 0.0 {
            return false;
        }
        let pos = planet.surface_point(d.dir);
        let near = ear.far(pos) < EARSHOT;
        match (d.ring, d.owned) {
            (true, false) => say(Sfx::Slam, -1.0, 1.0, pos),
            // (a Meteoric elite brings its own: `affixes::AffixFx::Slam`)
            (true, true) => {}
            // (and so do a spore, `gimmicks`, and a Mimic, which has just bitten the floor; and a
            // gnome has never made a sound in its life)
            _ if d.radius == SPORE_RADIUS || d.radius == GNOME_TOUCH || !near => {}
            // a shell, a diver
            (false, false) => say(Sfx::Boom, -2.0, 2.0, pos),
            _ if d.radius == SKIM_BLAST_RADIUS => say(Sfx::Boom, -1.0, 1.0, pos),
            // something that came up out of the ground under you
            _ => say(Sfx::Slam, -7.0, 5.0, pos),
        }
        false
    });
    for (e, tg, owned) in &drawn {
        was.insert(e, Drawn { left: tg.timer, dir: tg.dir, radius: tg.radius, ring: tg.ring, owned });
    }
}

/// The bosses. They roar when they turn up (the small ones: the big one has the band for that),
/// when they lose their temper, and every time they are about to hit the ground; and the Judge
/// has a light that you can hear coming round.
pub fn hear_the_bosses(
    desk: Res<Desk>,
    ear: Ear,
    me: Query<&Transform, With<LocalPlayer>>,
    bosses: Query<(&Enemy, &Transform, Option<(&AnubotBeam, &Fight)>), With<Boss>>,
    planet: Option<Res<CurrentPlanet>>,
    mut began: MessageReader<Began>,
    going: Going,
    mut held: Local<(f32, f32)>,
) {
    for b in began.read() {
        let Some(of) = throat(b.kind) else { continue };
        let (db, pitch) = match b.fight.step {
            Step::Enter if b.fight.phase > 0 => (2.0, 1.0),
            Step::Enter if !b.kind.def().is_stage_boss => (0.0, 0.0),
            Step::Warn if matches!(b.fight.does(b.kind), Does::Stomp | Does::Gavel | Does::Charge | Does::Bloom | Does::Rush) => (-1.0, 0.0),
            _ => continue,
        };
        let at = bosses.get(b.id).map_or(b.dir * 60.0, |(_, tf, _)| tf.translation);
        let (pan, away) = ear.place(at);
        desk.say(Cmd::Play(Cue { db: db + 0.5 * away, pitch, pan: 0.7 * pan, of, ..Cue::new(Sfx::BossRoar) }));
    }
    let going = going.on();
    let mut light = (0.0f32, 1.0f32);
    for (enemy, tf, beam) in &bosses {
        let Some((beam, f)) = beam.filter(|_| going && enemy.hp > 0.0) else { continue };
        // The sentence is that light from one end of the world to the other: it is wherever you are,
        // and in his shadow it goes over your head.
        if f.does(BossKind::Anubot) == Does::Sentence && matches!(f.step, Step::Warn | Step::Strike) {
            let shade = me.iter().next().zip(planet.as_deref()).is_some_and(|(m, planet)| {
                let mut lit = Vec::new();
                bosses::threats(BossKind::Anubot, f, enemy.dir, planet, &mut lit);
                lit.iter().all(|th| !matches!(th.shape, Shape::Flood { .. }) || th.shape.depth(m.translation.normalize_or(Vec3::Y), Ground::bare(planet)) <= 0.0)
            });
            light = match (f.step, shade) {
                (Step::Warn, _) => (0.10 + 0.55 * f.through(BossKind::Anubot).powi(2), 0.36 + 0.50 * f.through(BossKind::Anubot)),
                (_, true) => (0.42, 0.62),
                _ => (1.0, 0.94),
            };
            continue;
        }
        if beam.state == 0 {
            continue;
        }
        // it swells while he looks for you, and is loudest as it goes by
        let up = tf.translation.normalize_or_zero();
        let you = me.iter().next().map_or(Vec3::ZERO, |m| m.translation - tf.translation);
        let facing = beam.way.dot((you - up * you.dot(up)).normalize_or_zero()).max(0.0).powi(6);
        let near = 10f32.powf(ear.place(tf.translation).1 / 30.0);
        light = if beam.state == 1 {
            let t = (beam.since / beam.whole.max(0.1)).clamp(0.0, 1.0);
            ((0.18 + 0.40 * t) * near, 0.42 + 0.40 * t)
        } else {
            ((0.62 + 0.38 * facing) * near, 0.80 + 0.10 * facing)
        };
    }
    say_held(&desk, Hold::Verdict, light, &mut held);
}

// ---------------------------------------------------------------------------------------------
// Milo
// ---------------------------------------------------------------------------------------------

/// Whether somebody is talking in his ear. He listens. (`voice.rs` keeps it.)
#[derive(Resource, Default)]
pub struct Mic {
    pub busy: bool,
}

/// What he was doing a frame ago, and when he last made a noise about it.
#[derive(Clone, Copy)]
pub struct Breath {
    rest: f32,
    hp: f32,
    landings: u32,
    air_jumps: u32,
    launches: u32,
    rising: bool,
    aloft: f32,
    still: f32,
    /// Seconds until the next shiver, once The Static has come.
    cold: f32,
    bosses: usize,
    felled: bool,
    combos: u32,
}

/// He has no words. He has eight small noises, and saves them for when something happens to
/// him: none of them is ever heard twice in a breath, and he makes none while he is being talked
/// to, unless it hurts.
#[allow(clippy::type_complexity)]
pub fn hear_milo(
    desk: Res<Desk>,
    time: Res<Time<Real>>,
    (phase, run, comet, mic): (Res<RunPhase>, Option<Res<RunState>>, Option<Res<crate::comet::Comet>>, Res<Mic>),
    me: Query<(&Player, &PlayerState), With<LocalPlayer>>,
    (bosses, hush): (Query<(), With<Boss>>, Res<crate::bosses::Hush>),
    mut was: Local<Option<Breath>>,
) {
    let dt = time.delta_secs().min(0.1);
    let (Ok((p, ps)), Some(run)) = (me.single(), run) else {
        *was = None;
        return;
    };
    let mut now = Breath {
        rest: 1.0,
        hp: ps.hp + ps.shield,
        landings: p.landings,
        air_jumps: p.air_jumps,
        launches: p.launches,
        rising: p.rising,
        aloft: 0.0,
        still: 0.0,
        cold: 4.0,
        bosses: bosses.iter().count(),
        felled: run.boss_dead,
        combos: comet.map_or(0, |c| c.fires),
    };
    let Some(w) = *was else {
        *was = Some(now);
        return;
    };
    let playing = *phase == RunPhase::Playing && !ps.dead;
    let step = if playing && !hush.0 { dt } else { 0.0 };
    now.rest = (w.rest - step).max(-60.0);
    now.aloft = if p.grounded { 0.0 } else { w.aloft + step };
    now.still = if p.vel_t.length() < 0.4 && p.grounded { w.still + step } else { 0.0 };
    now.cold = if run.static_active { w.cold - step } else { 4.0 };
    let maybe = |odds: f32| rand::random::<f32>() < odds;
    let lost = w.hp - now.hp;
    // (what, how likely, how late, how long he is quiet after it)
    let noise = if !playing {
        None
    } else if hush.0 {
        // in front of somebody who waits for an answer he holds his breath, and lets it go when the
        // other one is gone, while everything is still quiet
        (now.felled && !w.felled).then_some((Sfx::Sigh, 1.3, 8.0))
    } else if lost > 0.18 * ps.stats.max_hp && w.rest < 2.2 {
        Some((Sfx::Yelp, 0.04, 3.4))
    } else if w.rest > 0.0 || mic.busy {
        None
    } else if lost > 0.5 && maybe(0.4) {
        Some((Sfx::Oof, 0.03, 3.0))
    } else if now.bosses > w.bosses {
        Some((Sfx::Gasp, 1.4, 6.0))
    } else if now.felled && !w.felled {
        Some((Sfx::Sigh, 5.2, 8.0))
    } else if now.combos > w.combos {
        Some((Sfx::Laugh, 0.5, 9.0))
    } else if now.cold <= 0.0 {
        now.cold = 19.0 + 14.0 * rand::random::<f32>();
        Some((Sfx::Shiver, 0.0, 5.0))
    } else if p.landings != w.landings && p.impact > 11.0 && maybe(0.6) {
        Some((Sfx::Oof, 0.05, 4.0))
    } else if (p.launches != w.launches && maybe(0.5)) || (now.aloft > 1.5 && w.aloft <= 1.5 && maybe(0.6)) {
        Some((Sfx::Whoa, 0.08, 7.0))
    } else if (p.air_jumps != w.air_jumps && maybe(0.35)) || (p.rising && !w.rising && maybe(0.14)) {
        Some((Sfx::Hup, 0.0, 2.6))
    } else if now.still > 9.0 {
        // nobody about, nowhere to be, a very long way from home
        now.still = -24.0;
        Some((Sfx::Sigh, 0.0, 6.0))
    } else {
        None
    };
    if let Some((sfx, late, rest)) = noise {
        now.rest = rest + late;
        desk.say(Cmd::Play(Cue { late, ..Cue::new(sfx) }));
    }
    *was = Some(now);
}
