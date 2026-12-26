//! THE BALLERINA, the Dark Moon: the figure off the music box that plays the lullaby, six metres
//! tall and one arm missing. While the tune plays she turns, and her skirt is a saw. When it stops
//! she stops, and looks for whoever is moving fastest: that is where she lands. So the thing to do
//! is what every child knows who ever played at statues; and then it is somebody else she finds.
//!
//! Her tune gets shorter. In the last quarter there are only the first three notes of it.

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::Ballerina;

/// Seconds to a note of her tune.
pub const NOTE: f32 = 0.27;

/// She turns for so many notes, stops, looks, and comes down on somebody.
const fn dance(notes: f32, look: f32, leap: f32, rest: f32) -> [Move; 4] {
    [m(Does::Dance, 0.8, NOTE * notes, 0.0), m(Does::Look, look, 0.0, 0.0), m(Does::Leap, leap, 0.2, rest), m(Does::Lost, 0.0, 3.0, 0.3)]
}

pub const PHASES: [Phase; 3] = [
    Phase { name: "", until: 0.62, enter: 1.8, moves: &dance(16.0, 1.15, 1.05, 1.5), round: 3 },
    Phase { name: "HALF A TUNE", until: 0.26, enter: 1.6, moves: &dance(8.0, 1.0, 0.95, 1.2), round: 3 },
    Phase { name: "THREE NOTES", until: 0.0, enter: 1.6, moves: &dance(3.0, 0.8, 0.85, 0.9), round: 3 },
];
const LOST: u8 = 3;

/// Her skirt: how wide it cuts, and how fast she goes with it.
pub const SKIRT: f32 = 3.5;
const GLIDE: f32 = 6.2;
/// Turns a second while the tune plays.
const TURNS: f32 = 1.35;
/// Where she lands, and how high she goes on the way.
const LAND_R: f32 = 4.4;
const LEAPS: f32 = 8.5;
/// Slower than this is standing still, to her; and she does not see further than that.
const STILL: f32 = 1.6;
const SEES: f32 = 34.0;

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase > 0 => w.reinforce(here, 5),
        (Step::Warn, Does::Look) => (me.f.aim, me.f.extra) = (here, 0.0),
        // nobody moved
        (Step::Warn, Does::Leap) if me.f.extra <= 0.0 => me.f.call(LOST),
        (Step::Warn, Does::Leap) => me.f.mark = here,
        _ => {}
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Strike, Does::Dance) => {
            if let Some(s) = w.nearest(here) {
                // (`way` is where she glides; which way she faces, turning, nobody can say)
                let weave = Quat::from_axis_angle(here, (me.f.t * 2.1).sin() * 0.45) * me.toward(s.dir);
                me.turn(weave, 1.9);
                if w.arc(here, s.dir) > 0.8 {
                    me.go(&w.planet, GLIDE);
                }
            }
        }
        (Step::Warn, Does::Look) => {
            // Whoever is moving fastest. Milo, if he is; and if he is not, one of the horde.
            let men = w.souls.iter().filter(|s| w.arc(here, s.dir) < SEES).map(|s| (s.dir, s.vel.length()));
            let man = men.max_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, v)| *v > STILL);
            let foe = || {
                let near = w.crowd.iter().filter(|e| e.hp > 0.0 && e.hover < 1.0 && w.arc(here, e.dir) < SEES * 0.6);
                near.max_by(|a, b| a.speed.total_cmp(&b.speed)).map(|e| (e.dir, e.speed))
            };
            if let Some((dir, v)) = man.or_else(foe) {
                (me.f.aim, me.f.extra) = (dir, v);
                me.f.way = turned(me.f.way, me.toward(dir), here, 5.0 * me.dt);
            } else {
                me.f.extra = 0.0;
            }
        }
        (Step::Warn, Does::Leap) if me.through() < 0.3 => {
            // where he will be if he goes on
            if let Some(s) = w.nearest(me.f.aim).filter(|s| w.arc(s.dir, me.f.aim) < 5.0) {
                let on = w.ahead(&s, 0.35);
                let far = w.arc(me.f.aim, on);
                me.f.aim = sphere::step_toward(me.f.aim, on, far.min(12.0 * me.dt) / w.planet.radius);
            }
        }
        _ => {}
    }
}

/// Up, and over, and down.
pub(super) fn track(f: &Fight) -> (Option<Vec3>, f32) {
    match (f.step, f.does(Ballerina)) {
        (Step::Warn, Does::Leap) => {
            let u = ((f.through(Ballerina) - 0.22) / 0.78).max(0.0);
            (Some(f.mark.slerp(f.aim, u * u * (3.0 - 2.0 * u)).normalize()), 4.0 * LEAPS * u * (1.0 - u))
        }
        (Step::Strike, Does::Leap) => (Some(f.aim), 0.0),
        // (over the horizon on the point of one shoe)
        (Step::Strike, Does::Dance) => (None, 0.10 * (f.t * TURNS * std::f32::consts::TAU).sin().abs()),
        _ => (None, 0.0),
    }
}

/// How far round she has turned since the tune began.
fn turn(f: &Fight) -> f32 {
    let full = TURNS * std::f32::consts::TAU;
    match (f.step, f.does(Ballerina)) {
        (Step::Warn, Does::Dance) => full * 0.5 * f.t * f.t / f.whole(Ballerina).max(0.1),
        (Step::Strike, Does::Dance) => full * (0.5 * phases(Ballerina)[f.phase as usize].moves[0].warn + f.t),
        (Step::Enter, _) => (1.0 - f.through(Ballerina)).powi(2) * 9.0,
        _ => 0.0,
    }
}

pub(super) fn facing(f: &Fight, up: Vec3) -> Quat {
    let base = sphere::frame_quat(up, flat(f.way, up)) * Quat::from_rotation_y(turn(f));
    match (f.step, f.does(Ballerina)) {
        // she tips into the leap, and out of it
        (Step::Warn, Does::Leap) => base * Quat::from_rotation_x(-0.5 * (f.through(Ballerina) * std::f32::consts::PI).sin()),
        // the last of the turn runs out of her: a figure on a spring
        (Step::Warn, Does::Look) => base * Quat::from_rotation_y(0.35 * (-5.0 * f.t).exp() * (f.t * 17.0).cos()),
        (Step::Strike, Does::Lost) => base * Quat::from_rotation_y((f.t * 1.4).sin() * 0.9),
        _ => base,
    }
}

pub(super) fn threats(f: &Fight, dir: Vec3, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(Ballerina), f.whole(Ballerina));
    let skirt = Shape::Disc { at: dir, r: SKIRT, hole: 0.0 };
    match (f.step, f.does(Ballerina)) {
        (Step::Warn, Does::Dance) => out.push(Threat::coming(skirt, left, whole)),
        (Step::Strike, Does::Dance) => out.push(Threat::during(skirt).worth(0.9).throws(4.0, 7.0)),
        (Step::Warn, Does::Leap) => out.push(Threat::once(Shape::Disc { at: f.aim, r: LAND_R, hole: 0.0 }, left, whole).worth(1.4).throws(8.0, 6.0)),
        _ => {}
    }
}

/// The skirt is a saw, and a saw turns blades; when it is still she is only china.
pub(super) fn guard(f: &Fight, g: &mut Guard) {
    g.take = match f.does(Ballerina) {
        Does::Dance => 0.7,
        Does::Look => 1.3,
        Does::Lost => 1.8,
        Does::Leap if f.step == Step::Rest => 1.5,
        _ => 1.0,
    };
}
