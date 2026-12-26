//! WHAT HIS HANDS FEEL. A pad has two motors, a slow heavy one and a quick light one, and this is
//! the only place that speaks to them. It listens where the sound and the shake listen (a foe that
//! turns white, a body that leaves, the blows he has had, the jolt under his boots, the slam) and
//! nobody in a fight has to know that it is there. What it means:
//!
//! * low and round: that was for HIM, and as much of it as the blow took of what he had left;
//! * short and high: that was him. One blow is a tap; a horde under a beam is a purr, however many
//!   of them there are, because a pad that never stops shaking says nothing;
//! * one heavy thump: a slam, his or somebody else's, and whatever else shakes the ground;
//! * two small ones: a level;
//! * a heart that is not his: three beats, and on the fourth the ground lets go (`bosses::beat`);
//! * and a hum that climbs for the last [`HUM_SECS`]: where he is standing something is about to
//!   come down. It asks the same things `peril` paints (a blow, a crack in the ground, a shot that
//!   is locked on him, whatever a boss is about to do, and what comes along the ground and wants
//!   jumping), so it is a warning that works in the dark, with the sound off, and with both eyes on
//!   somewhere else.
//!
//! The motors are told a level, and told again when it changes ([`Hands::step`] and [`speak`]):
//! blows laid on top of each other do not add up to a road drill, and when nobody has said
//! anything for a fifth of a second a pad goes quiet by itself, whatever has happened to the game.
//! Nothing hums under a page, or once a run is over.
//!
//! (Bevy 0.18 gives the light motor's share to the heavy one as well (`bevy_gilrs`, `rumble.rs`), so
//! `high` is kept low enough to be a tap on that one too.)
//!
//! Presentation only: not registered in `headless.rs`, which has the self-check.

use crate::bosses::{self, Boss, Fight, Ground, Threat};
use crate::config::*;
use crate::content::enemies::EnemyKind;
use crate::enemies::{aim_line, Beamer, CrackDecal, Enemy, Telegraph};
use crate::foley::Going;
use crate::fx::Shake;
use crate::input::robot::NotThere;
use crate::input::Acts;
use crate::interact::Pot;
use crate::orbit::{Gone, Heft};
use crate::planet::{CurrentPlanet, PropColliders};
use crate::player::{LocalPlayer, Player, PlayerId};
use crate::run::{PlayerState, RunPhase};
use crate::save::MetaSave;
use crate::sphere;
use crate::techs::{slam_reach, TechFx, TechFxMsg};
use crate::AppState;
use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::platform::collections::HashSet;
use bevy::prelude::*;
use std::time::Duration;

pub struct RumblePlugin;

impl Plugin for RumblePlugin {
    fn build(&self, app: &mut App) {
        // (after everybody who could have something to say)
        app.init_resource::<Hands>().add_systems(PostUpdate, (feel.run_if(in_state(AppState::InRun)), speak).chain());
    }
}

/// How long the pad goes on with what it was told last, and how often it is told at the most.
const LASTS: f32 = 0.2;
const OFTEN: f32 = 0.05;

/// One knock: so much on each motor, for so long, after so long.
#[derive(Clone, Copy, Debug)]
struct Knock {
    low: f32,
    high: f32,
    secs: f32,
    wait: f32,
    age: f32,
}

/// Everything that is going on in his hands.
#[derive(Resource, Default, Debug)]
pub struct Hands {
    knocks: Vec<Knock>,
    /// How many of them he is hitting, more or less, and how long since he last hit anybody.
    purr: f32,
    quiet: f32,
    hum: f32,
    /// What was told last, and how long ago.
    told: (f32, f32),
    since: f32,
    /// The most there was lately, for the pad that plays by itself (`input::robot`).
    lately: f32,
}

impl Hands {
    fn knock(&mut self, low: f32, high: f32, secs: f32) {
        self.after(0.0, low, high, secs);
    }
    fn after(&mut self, wait: f32, low: f32, high: f32, secs: f32) {
        self.knocks.push(Knock { low, high, secs, wait, age: 0.0 });
    }

    /// A blow that he has had: `took` of the `had` he had left, the way the glass and the sound
    /// count it.
    fn hurt(&mut self, took: f32, had: f32) {
        let k = (took / had.max(1.0) / 0.25).clamp(0.0, 1.0);
        self.knock(0.34 + 0.66 * k, 0.0, 0.13 + 0.25 * k);
    }

    /// He has hit `n` of them. The longer he had not, the plainer it is; and what comes thick and
    /// fast is only how loud it purrs.
    fn hit(&mut self, n: u32) {
        if self.quiet > RUMBLE_TAP_REST {
            let k = (self.quiet / RUMBLE_TAP_FULL).min(1.0);
            self.knock(0.0, RUMBLE_TAP * k, 0.05);
            self.quiet = 0.0;
        }
        self.purr = (self.purr + 0.06 * n as f32).min(1.0);
    }

    /// The most there was in about the last second.
    pub fn lately(&self) -> f32 {
        self.lately
    }

    /// Whoever was hitting and being warned is not any more. What has struck rings out.
    fn hush(&mut self) {
        (self.purr, self.hum) = (0.0, 0.0);
    }

    /// `dt` later: how hard each of the motors turns now.
    fn step(&mut self, dt: f32) -> (f32, f32) {
        self.quiet += dt;
        let (mut low, mut high) = (0.0f32, RUMBLE_PURR * self.purr.sqrt());
        self.purr *= (-dt / 0.16).exp();
        if self.purr < 0.01 {
            self.purr = 0.0;
        }
        for k in &mut self.knocks {
            k.wait -= dt;
            if k.wait <= 0.0 {
                // whole at once, and round at the end
                let left = 1.0 - (k.age / k.secs).min(1.0);
                let round = (left * 2.2).min(1.0);
                low = low.max(k.low * round);
                high = high.max(k.high * round);
                k.age += dt;
            }
        }
        self.knocks.retain(|k| k.wait > 0.0 || k.age < k.secs);
        if self.hum > 0.0 {
            low = low.max(HUM_LOW.0 + (HUM_LOW.1 - HUM_LOW.0) * self.hum * self.hum);
            high = high.max(HUM_HIGH.0 + (HUM_HIGH.1 - HUM_HIGH.0) * self.hum);
        }
        (low, high)
    }
}

/// How near it is, 0 to 1, that something comes down on somebody who stands `far` metres from the
/// middle of it: `reach` metres of it (none of that within `hole`), `left` seconds from now.
pub fn dread(far: f32, reach: f32, hole: f32, left: f32) -> f32 {
    if reach <= 0.0 || far > reach + 0.6 || far < hole - 0.3 || left <= 0.0 || left > HUM_SECS {
        return 0.0;
    }
    1.0 - left / HUM_SECS
}

/// What there is to feel.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn feel(
    time: Res<Time>,
    mut hands: ResMut<Hands>,
    phase: Res<RunPhase>,
    going: Going,
    shake: Res<Shake>,
    planet: Option<Res<CurrentPlanet>>,
    me: Query<(&Player, &PlayerId, &PlayerState), With<LocalPlayer>>,
    foes: Query<(Entity, &Enemy, Option<&Beamer>), Without<Pot>>,
    (blows, cracks): (Query<&Telegraph>, Query<&CrackDecal>),
    (theirs, rocks, mut all): (Query<(&Boss, &Enemy, &Fight)>, Option<Res<PropColliders>>, Local<Vec<Threat>>),
    (mut techs, mut gone): (MessageReader<TechFxMsg>, MessageReader<Gone>),
    mut white: Local<[HashSet<Entity>; 2]>,
    // what he had, how many blows, how much the ground shook, and which page it was
    mut last: Local<(f32, u32, f32, RunPhase)>,
) {
    let (had, blows_had, trauma, was) = *last;
    let Ok((body, id, ps)) = me.single() else { return };
    let (has, live) = (ps.hp.max(0.0) + ps.shield, going.on());
    *last = (has, ps.blows as u32, shake.trauma, *phase);

    // a level: the page comes up at once, and this is the last thing before it goes quiet
    if *phase == RunPhase::LevelUp && was == RunPhase::Playing {
        hands.after(0.0, 0.18, 0.42, 0.07);
        hands.after(0.14, 0.18, 0.42, 0.07);
    }
    if *phase == RunPhase::Dead && was != RunPhase::Dead {
        hands.knock(1.0, 0.3, 0.7);
    }
    if ps.blows as u32 != blows_had && had > has {
        hands.hurt(had - has, had);
    }
    let [before, now] = &mut *white;
    std::mem::swap(before, now);
    now.clear();
    let Some(planet) = planet.filter(|_| live) else {
        (techs.clear(), gone.clear());
        hands.hush();
        return;
    };
    let far = |dir: Vec3| sphere::arc_dist(body.dir, dir, planet.radius);

    // whatever shakes the ground shakes him
    let jolt = shake.trauma - trauma;
    if jolt > 0.05 {
        hands.knock((0.30 + 1.4 * jolt).min(1.0), 0.0, 0.14 + 0.4 * jolt);
    }
    for m in techs.read() {
        match m.fx {
            TechFx::Slam { owner, power, dir } if owner == id.0 || far(dir) < 8.0 => {
                let k = slam_reach(power).t * if owner == id.0 { 1.0 } else { 0.5 };
                hands.knock(0.45 + 0.55 * k, 0.35 * k, 0.16 + 0.12 * k);
            }
            TechFx::Blink { owner, .. } if owner == id.0 => hands.knock(0.0, 0.4, 0.09),
            _ => {}
        }
    }
    for g in gone.read() {
        let near = (1.0 - g.pos.distance(planet.surface_point(body.dir)) / RUMBLE_FAR).max(0.0);
        match g.heft {
            Heft::Crowd => {}
            Heft::Elite => hands.knock(0.62 * near, 0.4 * near, 0.18),
            // it falls, and then it lands
            Heft::Boss => {
                hands.knock(1.0, 0.5, 0.55);
                hands.after(0.65, 0.7, 0.0, 0.5);
            }
        }
    }

    // his blows: a foe that has been hit turns white, on every machine (`audio::hear_the_blows`)
    let mut n = 0;
    for (e, foe, _) in foes.iter().filter(|(_, foe, _)| foe.flash >= 0.5) {
        now.insert(e);
        n += u32::from(!before.contains(&e) && far(foe.dir) < RUMBLE_FAR);
    }
    if n > 0 {
        hands.hit(n);
    }

    // and what is about to come down
    let mut dreads = 0.0f32;
    for tg in &blows {
        let hole = if tg.ring { tg.radius * SLAM_SAFE_FRACTION } else { 0.0 };
        dreads = dreads.max(dread(far(tg.dir), tg.radius, hole, tg.timer));
    }
    for c in &cracks {
        dreads = dreads.max(dread(far(c.dir), BURROW_ERUPT_RADIUS, 0.0, c.timer));
    }
    for (_, foe, shot) in &foes {
        let Some(shot) = shot.filter(|b| b.charging > 0.0 && b.aim != Vec3::ZERO) else { continue };
        dreads = dreads.max(aimed_at(body.dir, foe.dir, foe.kind, shot, planet.radius));
    }
    // (somebody in the air jumped over it)
    let mut hum = if body.height < 2.0 { dreads } else { 0.0 };
    // (and whatever a boss does says itself how high it reaches)
    let ground = Ground { planet: &planet, rocks: rocks.as_ref().map_or(&[], |r| &r.0) };
    for (b, e, f) in &theirs {
        // (wherever on the planet he is, and whether he has his feet on the ground or not)
        let beat = bosses::beat(b.kind, f, time.delta_secs());
        if beat > 0.0 {
            hands.knock(beat, 0.0, 0.13);
            hands.after(0.18, 0.55 * beat, 0.0, 0.12);
        }
        if let Some(left) = bosses::next_on_him(b.kind, f, e.dir, (body.dir, body.height), ground, &mut all) {
            hum = hum.max(dread(0.0, 1.0, 0.0, left));
        }
    }
    hands.hum = hum;
}

/// The same for a shot that comes along the ground: is he in the lane?
fn aimed_at(me: Vec3, from: Vec3, kind: EnemyKind, shot: &Beamer, radius: f32) -> f32 {
    let (long, _, lock) = aim_line(kind);
    let far = sphere::arc_dist(from, me, radius);
    if shot.charging > lock || far > long {
        return 0.0;
    }
    let to = (me - from * me.dot(from)).normalize_or_zero();
    let aside = (1.0 - to.dot(shot.aim).clamp(-1.0, 1.0).powi(2)).sqrt() * far;
    if to.dot(shot.aim) <= 0.0 { 0.0 } else { dread(aside, 0.7, 0.0, shot.charging) }
}

/// Tell the pad he has in his hand.
fn speak(
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    acts: Res<Acts>,
    save: Res<MetaSave>,
    mut hands: ResMut<Hands>,
    real: Query<(), (With<Gamepad>, Without<NotThere>)>,
    mut out: MessageWriter<GamepadRumbleRequest>,
    mut set: Local<Option<f32>>,
) {
    let much = save.hands.rumble(save.shake_scale);
    // (whoever turns it up or down gets to know what he has turned)
    if set.replace(much).is_some_and(|was| was != much) {
        hands.knock(0.7, 0.0, 0.16);
        hands.after(0.2, 0.0, RUMBLE_TAP, 0.06);
    }
    if *state.get() != AppState::InRun {
        hands.hush();
    }
    // (a frame that took half a second is not half a second of shaking)
    let dt = time.delta_secs().min(0.1);
    let (low, high) = hands.step(dt);
    let want = ((low * much).clamp(0.0, 1.0), (high * much).clamp(0.0, 1.0));
    hands.lately = want.0.max(want.1).max(hands.lately - time.delta_secs());
    hands.since += dt;
    let (had, since) = (hands.told, hands.since);
    let nothing = |(a, b): (f32, f32)| a.max(b) < 0.015;
    let other = (want.0 - had.0).abs().max((want.1 - had.1).abs()) > 0.04 || nothing(want) != nothing(had);
    let sudden = want.0 > had.0 + 0.15 || want.1 > had.1 + 0.15;
    if !((other && (since > OFTEN || sudden)) || (!nothing(want) && since > LASTS * 0.6)) {
        return;
    }
    (hands.told, hands.since) = (want, 0.0);
    if crate::dev_flag("--felt") {
        info!("FELT {:.2} {:.2}", want.0, want.1);
    }
    let Some(gamepad) = acts.pad().filter(|p| real.contains(*p)) else { return };
    out.write(GamepadRumbleRequest::Stop { gamepad });
    if !nothing(want) {
        out.write(GamepadRumbleRequest::Add { duration: Duration::from_secs_f32(LASTS), intensity: GamepadRumbleIntensity { strong_motor: want.0, weak_motor: want.1 }, gamepad });
    }
}

/// A bite is a knock and a mauling is a mauling, a horde purrs, a warning climbs, and all of it
/// ends.
pub fn self_check() -> Result<(), String> {
    const DT: f32 = 1.0 / 60.0;
    let run = |h: &mut Hands, secs: f32| {
        let mut m = (0.0f32, 0.0f32);
        for _ in 0..(secs / DT) as u32 {
            let (l, g) = h.step(DT);
            m = (m.0.max(l), m.1.max(g));
        }
        m
    };
    let mut h = Hands::default();
    h.hurt(2.0, 100.0);
    let bite = run(&mut h, 1.0).0;
    h.hurt(30.0, 100.0);
    let maul = run(&mut h, 1.0).0;
    if !(0.3..0.5).contains(&bite) || maul < 0.95 {
        return Err(format!("a bite is felt at {bite:.2} and a mauling at {maul:.2}"));
    }
    if h.step(DT) != (0.0, 0.0) || !h.knocks.is_empty() {
        return Err("a blow is still being felt a second later".into());
    }
    // one blow after a rest is a tap; thirty, a hundred, three hundred a second are a purr
    let mut h = Hands { quiet: 9.0, ..default() };
    h.hit(1);
    let tap = run(&mut h, 0.03).1;
    let mut purrs = Vec::new();
    for every in [2, 1, 1] {
        let each = if purrs.len() == 2 { 5 } else { 1 };
        let mut m = 0.0f32;
        for f in 0..180 {
            if f % every == 0 {
                h.hit(each);
            }
            let (_, g) = h.step(DT);
            m = if f > 60 { m.max(g) } else { 0.0 };
        }
        purrs.push(m);
    }
    if tap < 0.3 || purrs.iter().any(|p| *p > 0.75 * tap || *p < 0.05) || purrs[2] > 1.7 * purrs[0] {
        return Err(format!("one blow is felt at {tap:.2}, and 30, 60 and 300 a second at {purrs:.2?}"));
    }
    h.hush();
    if run(&mut h, 0.3) != (0.0, 0.0) && h.step(DT) != (0.0, 0.0) {
        return Err("it goes on purring under a page".into());
    }
    // it climbs, it stops where he is safe, and it says nothing before its time
    let climb: Vec<f32> = [0.5, 0.39, 0.3, 0.2, 0.1, 0.01].iter().map(|l| dread(1.0, 3.0, 0.0, *l)).collect();
    if climb[0] != 0.0 || climb.windows(2).any(|w| w[1] <= w[0]) {
        return Err(format!("the warning does not climb: {climb:.2?}"));
    }
    if dread(4.0, 3.0, 0.0, 0.1) != 0.0 || dread(1.0, 6.0, 2.1, 0.1) != 0.0 || dread(1.0, 0.0, 0.0, 0.1) != 0.0 || dread(1.0, 3.0, 0.0, 0.0) != 0.0 {
        return Err("he is warned of something that will not hit him".into());
    }
    // down to nothing, and nothing to begin with for somebody who has the shake off
    let mut hands = crate::input::Habits::default();
    if hands.rumble(1.0) != RUMBLE || hands.rumble(0.0) != 0.0 {
        return Err("to begin with it should be felt, unless the shake is off".into());
    }
    hands.rumble = Some(0.0);
    if hands.rumble(1.0) != 0.0 {
        return Err("it cannot be turned off".into());
    }
    Ok(())
}
