//! THE PARTY LINE, the Dark Moon: a red telephone box, ringing. It does not walk: it is here, and
//! then it rings over there. Every ring is a shock along the ground, and you jump it. Between two
//! of them the light in the box is on, and if you are beside it you can pick up. There is nobody
//! there. The box is so surprised that for five seconds it stands still; and everybody of the horde
//! within earshot stands still with it, for they would like to know who it was, too.
//!
//! It is here to teach one thing, and the one who needs to be taught it is not you
//! (`cosmonaut`).

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::PartyLine;
use crate::interact::{InteractPrompt, Thing, Use};
use crate::player::{InputIntent, LocalPlayer, PlayerId};

pub const PHASES: [Phase; 2] = [
    Phase {
        name: "",
        until: 0.5,
        enter: 1.6,
        moves: &[m(Does::Ring, 0.95, 1.5, 0.0), m(Does::Lit, 0.0, 1.9, 0.15), m(Does::Hop, 0.55, 0.95, 0.35), m(Does::Surprised, 0.0, 5.0, 0.6)],
        round: 3,
    },
    Phase {
        name: "IT HAS YOU ON HOLD",
        until: 0.0,
        enter: 1.6,
        moves: &[
            m(Does::Ring, 0.85, 0.55, 0.0),
            m(Does::Ring, 0.55, 1.5, 0.0),
            m(Does::Lit, 0.0, 1.7, 0.10),
            m(Does::Hop, 0.45, 0.85, 0.25),
            m(Does::Surprised, 0.0, 5.0, 0.6),
        ],
        round: 4,
    },
];

/// Its place among the things a hand can be laid on (`interact::Thing`).
pub const PHONE: Thing = Thing(32);
/// Which of a phase's moves the surprise is: the last of them, and only somebody who picks up
/// makes it do that.
pub fn surprise(f: &Fight) -> u8 {
    PHASES[f.phase as usize].moves.len() as u8 - 1
}
/// How near he has to be.
pub const REACH: f32 = 3.4;
/// A ring: how fast it goes, how thick and how high.
const RING: (f32, f32, f32) = (11.0, 1.2, 0.7);
/// Where it comes down next, this far from whoever is nearest.
const HOPS: (f32, f32) = (7.0, 12.0);
const DROP_R: f32 = 2.6;
const DROP_M: f32 = 9.0;
/// Whoever is this near to it when somebody picks up holds his breath; and from this second on it is
/// fewer and fewer of them, until the receiver is back on its hook.
const EARSHOT: (f32, f32) = (10.0, 3.2);

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase == 1 => w.reinforce(here, 6),
        (Step::Strike, Does::Hop) => {
            me.f.mark = here;
            if let Some(s) = w.nearest(here) {
                let mut rng = rand::thread_rng();
                let way = Quat::from_axis_angle(s.dir, rng.gen_range(-1.9..1.9)) * toward(s.dir, here).unwrap_or(me.f.way);
                me.f.aim = sphere::offset_dir(s.dir, way, rng.gen_range(HOPS.0..HOPS.1), w.planet.radius);
                me.f.way = flat(toward(me.f.aim, s.dir).unwrap_or(me.f.way), me.f.aim);
            }
        }
        _ => {}
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    // its door is always to you
    if let Some(s) = w.nearest(me.e.dir).filter(|_| !matches!(me.f.step, Step::Strike) || me.f.does(me.kind) == Does::Lit) {
        me.turn(me.toward(s.dir), 2.2);
    }
}

/// Gone, and then it comes down over there.
pub(super) fn track(f: &Fight) -> (Option<Vec3>, f32) {
    if !f.is(PartyLine, Does::Hop, Step::Strike) {
        return (None, 0.0);
    }
    let k = f.through(PartyLine);
    if k < AWAY { (Some(f.mark), 0.0) } else { (Some(f.aim), DROP_M * (1.0 - ((k - AWAY) / (1.0 - AWAY)).powi(2))) }
}

/// For this much of a hop it is nowhere at all.
const AWAY: f32 = 0.55;
pub(super) fn away(f: &Fight) -> bool {
    f.is(PartyLine, Does::Hop, Step::Strike) && f.through(PartyLine) < AWAY
}

/// How far it has gone quiet round it (`cosmonaut::spellbound`).
pub fn earshot(f: &Fight, dir: Vec3) -> Option<Shape> {
    let on = f.is(PartyLine, Does::Surprised, Step::Strike);
    let hangs_up = ((f.t - EARSHOT.1) / (f.whole(PartyLine) - EARSHOT.1)).clamp(0.0, 1.0);
    on.then(|| Shape::Disc { at: dir, r: EARSHOT.0 * (f.t / 0.35).min(1.0) * (1.0 - hangs_up * hangs_up), hole: 0.0 })
}

/// Is somebody meant to pick up?
pub fn rings_for(f: &Fight) -> bool {
    f.is(PartyLine, Does::Lit, Step::Strike)
}

/// It shakes when it rings, and leans on its corner when it is astonished.
pub(super) fn facing(f: &Fight, up: Vec3) -> Quat {
    let base = sphere::frame_quat(up, flat(f.way, up));
    let k = f.through(PartyLine);
    let (rock, nod) = match (f.step, f.does(PartyLine)) {
        // (two short ones, a breath, two short ones: that is how it rang where it comes from)
        (Step::Warn, Does::Ring) => {
            let on = if (f.t * 4.2).fract() < 0.7 { 1.0 } else { 0.2 };
            ((f.t * 62.0).sin() * 0.075 * on * (0.4 + 0.6 * k), 0.0)
        }
        (Step::Strike, Does::Ring) => (0.0, -0.16 * (-6.0 * f.t).exp()),
        (Step::Warn, Does::Hop) => ((f.t * 30.0).sin() * 0.05, 0.0),
        (Step::Strike, Does::Surprised) => {
            let gone = (f.t / 0.35).min(1.0);
            (0.13 * gone * (1.0 - ((k - 0.92) / 0.08).clamp(0.0, 1.0)), 0.10 * (-3.0 * f.t).exp() * (f.t * 14.0).cos())
        }
        (Step::Enter, _) if f.phase > 0 => ((f.t * 44.0).sin() * 0.10 * (1.0 - k), 0.0),
        _ => (0.0, 0.0),
    };
    base * Quat::from_rotation_z(rock) * Quat::from_rotation_x(nod)
}

pub(super) fn threats(f: &Fight, dir: Vec3, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(PartyLine), f.whole(PartyLine));
    let going = |secs: f32| Threat::during(Shape::Wave { at: dir, r: 1.7 + RING.0 * secs, deep: RING.1, pace: RING.0 }).high(RING.2).throws(4.5, 4.0);
    // (the first of two goes on under the second's warning)
    if let (Step::Warn, Does::Ring, Some(before)) = (f.step, f.does(PartyLine), PHASES[f.phase as usize].moves[..f.at as usize].last()) {
        out.push(going(before.strike + f.t));
    }
    match (f.step, f.does(PartyLine)) {
        (Step::Warn, Does::Ring) => out.push(Threat::coming(Shape::Wave { at: dir, r: 1.7, deep: RING.1, pace: RING.0 }, left, whole).high(RING.2)),
        (Step::Strike, Does::Ring) => out.push(going(f.t)),
        (Step::Strike, Does::Hop) => out.push(Threat::once(Shape::Disc { at: f.aim, r: DROP_R, hole: 0.0 }, left, whole).worth(1.2).throws(6.0, 5.0)),
        _ => {}
    }
}

pub(super) fn guard(f: &Fight, g: &mut Guard) {
    if f.does(PartyLine) == Does::Surprised {
        g.take = 2.4;
    }
}

/// Every machine, for the man who sits at it: a telephone within reach that wants picking up, and
/// what USE does to it. (After `interact_system`, which has the prompt before anybody else.)
#[allow(clippy::type_complexity)]
pub fn phones(
    acts: Res<crate::input::Acts>,
    phase: Res<crate::run::RunPhase>,
    planet: Res<CurrentPlanet>,
    bosses: Query<(&Boss, &Enemy, &Fight)>,
    me: Query<(&Player, &PlayerId, &InputIntent, &PlayerState), With<LocalPlayer>>,
    mut prompt: ResMut<InteractPrompt>,
    mut uses: MessageWriter<Use>,
    mut sfx: MessageWriter<SfxMsg>,
    mut hung_up: Local<f32>,
    time: Res<Time<Real>>,
    hush: Res<Hush>,
) {
    // (nobody else has anything to say to him meanwhile, and nobody else clears the line)
    if hush.0 {
        prompt.0 = None;
    }
    let Ok((p, id, intent, ps)) = me.single() else { return };
    if *phase != crate::run::RunPhase::Playing || ps.dead {
        return;
    }
    for (b, e, f) in &bosses {
        let (thing, reach, line, says) = match b.kind {
            BossKind::PartyLine if rings_for(f) => (PHONE, REACH, "[use] Pick up", Some(Sfx::PickUp)),
            BossKind::HollowCosmonaut if f.is(b.kind, Does::Wait, Step::Strike) => (cosmonaut::ANSWER, cosmonaut::ANSWER_REACH, "[use] Answer", Some(Sfx::PickUp)),
            // (from wherever he stands. It is a wave)
            BossKind::TheHand if hand::farewell::waves(f) => (hand::farewell::WAVE_BACK, f32::INFINITY, "[use] Wave back", None),
            _ => continue,
        };
        if sphere::arc_dist(p.dir, e.dir, planet.radius) > reach {
            continue;
        }
        prompt.0 = Some(line.into());
        if (acts.just(crate::input::Act::Use) || intent.interact) && time.elapsed_secs() > *hung_up {
            // (once is enough: the host will say what comes of it)
            *hung_up = time.elapsed_secs() + 0.6;
            uses.write(Use { by: id.0, thing, paid: 0 });
            if let Some(says) = says {
                sfx.write(SfxMsg(says));
            }
        }
    }
}
