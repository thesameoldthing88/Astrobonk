//! THE JACK, Pebble: a box on two feet, with a crank on its right hand side that nobody turns. It plays
//! the tune, one note to a hop, and faster every time. Everybody knows how that goes; and where the
//! last note is missing, he is: twelve metres up, and nine metres round.
//!
//! * THE NOTE BEFORE THE LAST IS YOUR CUE. The ring he makes runs along the ground: whoever has jumped
//!   on that note is in the air when it comes. (Or he has been running since the note he stood still on.)
//! * THE CRANK can be hit, from the side it is on, for as long as he walks: then it goes backwards, and
//!   the tune begins again, slower. Once a tune.
//! * At half health the lid is off for good, and he has found out that it also works sideways.
//!
//! His body is `rig::jack`, what it is made of `horde::toys::jack`.

use super::arena::{Arena, Me};
use super::noise::{At, Note};
use super::*;
use crate::bits::{Bit, Bits, Shape as Form, CREAM, WHITE_HOT};
use crate::content::enemies::BossKind::TheJack;

/// What is on his roller, in semitones over middle C. There were nine once.
pub const TUNE: [i8; 8] = [7, 16, 14, 12, 14, 12, 9, 7];
/// He hops on so many of them, and stands still for the rest.
pub const WALKS: usize = 5;
/// Sideways he only plays the end of it.
const HALF: usize = 4;

const fn tune(beat: f32, rest: f32) -> Move {
    m(Does::Tune, beat * TUNE.len() as f32, 0.55, rest)
}
const fn jab(beat: f32, rest: f32) -> Move {
    m(Does::Jab, beat * HALF as f32, 0.40, rest)
}

/// (After the rounds: what he is set back to, when there is nothing slower.)
pub const PHASES: [Phase; 2] = [
    Phase { name: "", until: 0.5, enter: 2.3, moves: &[tune(0.46, 2.1), tune(0.40, 2.1), tune(0.35, 2.1), tune(0.30, 2.9), tune(0.54, 2.3)], round: 4 },
    Phase {
        name: "THE LID IS OFF",
        until: 0.0,
        enter: 1.9,
        moves: &[tune(0.38, 1.9), jab(0.36, 0.9), jab(0.31, 1.1), tune(0.31, 1.9), jab(0.31, 0.8), jab(0.28, 0.8), jab(0.26, 1.6), tune(0.52, 2.3)],
        round: 7,
    },
];

/// How far it goes round him, and how high a man has to be to have it go by under him.
pub const BLOW: f32 = 9.0;
const HIGH: f32 = 1.5;
/// How long before that it is painted, at the least.
const TOLD: f32 = 1.2;
/// How far he comes along the ground, and half as wide.
pub const JAB: (f32, f32) = (14.0, 1.75);
/// Metres to a hop, how high it is, and how much of a note it takes.
const HOP: (f32, f32, f32) = (2.3, 0.42, 0.62);
/// How nearly from the side one has to come to hit the crank (a cosine), and from how far.
const CRANK: (f32, f32) = (0.50, 17.0);

/// Seconds to a note.
pub fn beat(f: &Fight) -> f32 {
    f.doing(TheJack).warn / notes(f).len() as f32
}

/// The notes of what he is at.
pub fn notes(f: &Fight) -> &'static [i8] {
    if f.does(TheJack) == Does::Jab { &TUNE[TUNE.len() - HALF..] } else { &TUNE }
}

/// Which note he is on, and how far through it.
pub fn note(f: &Fight) -> (usize, f32) {
    let x = f.t / beat(f);
    (x as usize, x.fract())
}

/// While he plays, nobody else does: it is his tune now, and there is a note missing from it that
/// somebody has to hear coming. (The band is still there. It is holding its breath.)
pub fn still(f: &Fight) -> f32 {
    let plays = f.step == Step::Warn && matches!(f.does(TheJack), Does::Tune | Does::Jab);
    if plays { (f.t * 5.0).clamp(0.0, 1.0) * 0.62 } else { 0.0 }
}

/// Somebody has hit the crank, and this is him beginning again. (`extra` is the number of that tune.)
pub fn knocked(f: &Fight) -> bool {
    f.does(TheJack) == Does::Tune && f.extra == f.n as f32
}

/// Is he in the middle of a hop, and how far through that?
fn hop(f: &Fight) -> Option<f32> {
    let (i, u) = note(f);
    (f.is(TheJack, Does::Tune, Step::Warn) && i < WALKS && u < HOP.2).then_some(u / HOP.2)
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    if me.f.step == Step::Enter {
        me.f.extra = -1.0;
        if me.f.phase > 0 {
            w.reinforce(me.e.dir, 6);
        }
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let Some(s) = w.nearest(me.e.dir) else { return };
    let to = me.toward(s.dir);
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) => me.turn(to, 1.6),
        (Step::Warn, Does::Tune) => {
            // (slowly: whoever wants to be on the side of the crank can get there)
            me.turn(to, if note(me.f).0 < WALKS { 1.15 } else { 0.25 });
            if hop(me.f).is_some() && w.arc(me.e.dir, s.dir) > 2.8 {
                me.go(&w.planet, HOP.0 / (HOP.2 * beat(me.f)));
            }
        }
        (Step::Warn, Does::Jab) if me.through() < 0.55 => me.turn(me.toward(w.ahead(&s, 0.25)), 4.6),
        _ => {}
    }
}

/// HOST: whatever hits him from that side has hit the crank.
pub(super) fn crank(planet: Res<CurrentPlanet>, mut hits: MessageReader<HitMsg>, men: Query<&Player>, mut q: Query<(&Boss, &Enemy, &mut Fight)>) {
    for h in hits.read() {
        let Ok((b, e, mut f)) = q.get_mut(h.target) else { continue };
        let on = b.kind == TheJack && f.is(TheJack, Does::Tune, Step::Warn) && note(&f).0 < WALKS && f.t > 0.2 && !knocked(&f);
        let Some(from) = h.source.filter(|_| on).and_then(|s| men.get(s).ok()).map(|p| p.dir) else { continue };
        let right = f.way.cross(e.dir);
        if toward(e.dir, from).is_none_or(|to| to.dot(right) < CRANK.0) || sphere::arc_dist(from, e.dir, planet.radius) > CRANK.1 {
            continue;
        }
        // back a cog: to the tune before this one, or to the slowest there is
        let table = &phases(TheJack)[f.phase as usize];
        let slower = |at: usize| table.moves[at].does == Does::Tune && table.moves[at].warn > f.doing(TheJack).warn;
        let to = (0..table.moves.len()).filter(|at| slower(*at)).min_by(|a, b| table.moves[*a].warn.total_cmp(&table.moves[*b].warn)).unwrap_or(f.at as usize);
        f.call(to as u8);
        f.extra = f.n as f32;
    }
}

/// He goes where he is walked; and he hops.
pub(super) fn track(f: &Fight) -> (Option<Vec3>, f32) {
    (None, hop(f).map_or(0.0, |u| HOP.1 * 4.0 * u * (1.0 - u)))
}

pub(super) fn threats(f: &Fight, dir: Vec3, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(TheJack), f.whole(TheJack));
    match (f.step, f.does(TheJack)) {
        // (from the note he stands still on)
        (Step::Warn, Does::Tune) => {
            let told = (beat(f) * (TUNE.len() - WALKS) as f32).max(TOLD);
            if left <= told {
                out.push(Threat::once(Shape::Disc { at: dir, r: BLOW, hole: 0.0 }, left, told).high(HIGH).worth(1.3).throws(13.0, 8.0));
            }
        }
        (Step::Warn, Does::Jab) => {
            out.push(Threat::once(Shape::Stripe { from: dir, way: f.way, start: 1.0, long: JAB.0, half: JAB.1 }, left, whole).high(2.2).throws(9.0, 13.0));
        }
        _ => {}
    }
}

/// Tin, for as long as he is in it; and when he hangs out of it with his head going round, he is not.
pub(super) fn guard(f: &Fight, g: &mut Guard) {
    g.take = match (f.step, f.does(TheJack)) {
        (Step::Strike | Step::Rest, _) => 1.6,
        _ if f.phase == 0 => 0.85,
        _ => 1.0,
    };
}

pub(super) fn tall(f: &Fight) -> f32 {
    match (f.step, f.does(TheJack)) {
        (Step::Strike, Does::Tune) => 9.0,
        _ if f.phase > 0 => 6.6,
        _ => 4.0,
    }
}

// ─── what one hears and sees of it ──────────────────────────────────────────

pub(super) fn score(f: &Fight, out: &mut Vec<Note>) {
    use At::It;
    match (f.step, f.does(TheJack)) {
        (Step::Enter, _) if f.phase == 0 => out.extend([
            (ARRIVES, Sfx::Slam, -2.0, 4.0, It),
            (0.75, Sfx::Boing, -4.0, 3.0, It),
            (1.10, Sfx::Creak, 2.0, 0.0, It),
            (1.72, Sfx::Clack, 6.0, -5.0, It),
        ]),
        (Step::Enter, _) => out.extend([(0.30, Sfx::Sproing, 4.0, 3.0, It), (0.32, Sfx::Slam, -5.0, 7.0, It), (0.95, Sfx::Clack, 5.0, -7.0, It)]),
        (Step::Warn, Does::Tune | Does::Jab) => {
            let gap = beat(f);
            let hops = if f.does(TheJack) == Does::Tune { WALKS } else { 0 };
            for (i, n) in notes(f).iter().enumerate() {
                let t = i as f32 * gap;
                out.push((t, Sfx::Comb, 6.0, *n as f32, It));
                // (his feet are a beat of their own, behind it)
                if i < hops {
                    out.push((t + gap * HOP.2, Sfx::Clack, -1.0, -9.0 + (i % 2) as f32 * 3.0, It));
                }
            }
            if knocked(f) {
                out.extend([(0.0, Sfx::Clack, 9.0, 5.0, It), (0.05, Sfx::Creak, 5.0, 5.0, It)]);
            }
        }
        (Step::Strike, Does::Tune) => out.extend([(0.0, Sfx::Sproing, 8.0, 0.0, It), (0.0, Sfx::Slam, 1.0, 2.0, It), (0.0, Sfx::Boom, -4.0, 4.0, It)]),
        (Step::Strike, Does::Jab) => out.extend([(0.0, Sfx::Sproing, 6.0, 4.0, It), (0.0, Sfx::Whoosh, 8.0, 0.0, It), (0.05, Sfx::Slam, -4.0, 6.0, It)]),
        (Step::Rest, does) => {
            // (in he goes)
            let whole = f.whole(TheJack);
            out.push((0.35, Sfx::Boing, -5.0, -4.0, It));
            if does == Does::Tune && f.phase == 0 {
                out.push((whole - 0.10, Sfx::Clack, 7.0, -5.0, It));
            }
        }
        _ => {}
    }
}

/// When he comes down (his entrance).
pub const ARRIVES: f32 = 0.30;

/// What flies: `began` is a step of his.
pub(super) fn flies(b: &mut Bits, planet: &CurrentPlanet, g: &Began) -> f32 {
    let (f, up) = (&g.fight, g.dir);
    let foot = planet.surface_point(up);
    match (f.step, f.does(TheJack)) {
        (Step::Strike, Does::Tune) => {
            let (x, z) = sphere::tangent_frame(up);
            b.ring(foot + up * 0.25, up, BLOW, 0.34, 0.16, WHITE_HOT);
            for i in 0..26 {
                let (s, c) = ((i as f32 + 0.5 * (i % 2) as f32) / 26.0 * std::f32::consts::TAU).sin_cos();
                let out = x * c + z * s;
                b.puff(foot + out * 2.2 + up * 0.3, up, out * (BLOW * 2.1) + up * 1.2, 0.75, 0.55);
            }
            // paper, that was in there with him
            for i in 0..22u32 {
                let (a, q) = (crate::bits::hash(i, 5) * std::f32::consts::TAU, crate::bits::hash(i, 6));
                let out = x * a.cos() + z * a.sin();
                let col = [CREAM, Vec3::new(1.5, 0.95, 0.16), Vec3::new(0.30, 0.72, 1.6), Vec3::new(1.5, 0.42, 0.72)][i as usize % 4];
                let v = out * (2.0 + 7.0 * q) + up * (13.0 + 12.0 * crate::bits::hash(i, 7));
                b.add(Bit::new(Form::Chip, foot + up * 3.0, up, 0.17 + 0.10 * q, 2.0 + q, col).vel(v).drag(1.5).falls(5.0).spin(a, 8.0 - 16.0 * q));
            }
            0.55
        }
        (Step::Strike, Does::Jab) => {
            for i in 0..8 {
                let on = sphere::offset_dir(up, f.way, 1.5 + JAB.0 / 8.0 * i as f32, planet.radius);
                b.dust(planet.surface_point(on), on, flat(f.way, on) * 5.0, 3, 2.6, 0.42);
            }
            0.36
        }
        (Step::Warn, Does::Tune) if knocked(f) => {
            let axle = foot + up * 2.0 + f.way.cross(up) * 1.6;
            b.add(Bit::new(Form::Burst { points: 9 }, axle, up, 1.5, 0.22, WHITE_HOT).to(Vec3::new(1.6, 1.1, 0.3)));
            for i in 0..9 {
                let a = i as f32 * 2.4;
                let v = (f.way * a.cos() + up * a.sin() + f.way.cross(up) * 0.8) * 7.0;
                b.add(Bit::new(Form::Spark, axle, up, 0.18, 0.4, WHITE_HOT).to(Vec3::new(1.6, 0.9, 0.2)).vel(v).falls(9.0));
            }
            0.0
        }
        _ => 0.0,
    }
}

/// Rules-check: the tune gets faster, a hit on the crank never makes it quicker, and whoever hears it
/// out has the time to get away or to jump.
pub(super) fn self_check() -> Result<(), String> {
    for ph in &PHASES {
        let tunes: Vec<f32> = ph.moves[..ph.round].iter().filter(|mv| mv.does == Does::Tune).map(|mv| mv.warn).collect();
        if tunes.windows(2).any(|w| w[1] >= w[0]) {
            return Err("the Jack does not play faster every time".into());
        }
        let slowest = ph.moves.iter().skip(ph.round).all(|mv| mv.does == Does::Tune && tunes.iter().all(|t| *t < mv.warn));
        if !slowest || ph.moves.len() != ph.round + 1 {
            return Err("there is nothing the Jack's crank could be set back to".into());
        }
    }
    let mut f = Fight { step: Step::Warn, ..Fight::new(Vec3::Y, Vec3::NEG_Z) };
    f.t = f.whole(TheJack) - 0.5 * beat(&f);
    let mut out = Vec::new();
    threats(&f, f.mark, &mut out);
    let [th] = out[..] else { return Err("nothing is painted on the note before the last".into()) };
    // (somebody who jumps with that note: is he up there when it comes, and for long enough?)
    let (gravity, up) = (crate::worlds::pebble::def().gait.gravity, crate::config::PLAYER_JUMP_VEL);
    let high = |t: f32| up * t - 0.5 * gravity * t * t;
    if high(beat(&f)) <= th.high || high(beat(&f) + 0.3) <= th.high {
        return Err(format!("who jumps on the note before the last is {:.1} m up when the Jack comes, and {:.1} m is what it takes", high(beat(&f)), th.high));
    }
    Ok(())
}
