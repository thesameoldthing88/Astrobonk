//! THE FIVE SHOTS (`docs/ACT_THREE.md` §2): what is on the television between two worlds. They belong to
//! the doors, so whoever gets that far sees them in order; each is one camera that does not move, seven
//! seconds, and a thing that nobody explains.
//!
//! | Door | |
//! |---|---|
//! | the Moon | he is looking down the hall, at a front door with a round window. The line clicks. He looks at us |
//! | Mars | he walks up to the glass and knocks on it. Somebody knocks back |
//! | Pebble | he is moving his rock |
//! | Brrrr-9 | the rock is where he wanted it |
//! | the Dark Moon | the first picture again, without him. (The flap in the front door is still swinging.) |
//!
//! [`TABLE`] has how long each of them is and what is said to it; [`stage`] where everything stands when
//! the picture comes on; and there is one function for each that says what everybody does, picture by
//! picture, from the seconds on air ([`Scene`]). The first time and the second they are as they were
//! written. From the third time on there is something different about them ([`take`]).
//!
//! `--dev --visit shot:moon` (`:N` for the Nth time he sees it) with `tools/dev/reel.sh` films them.

use super::props::{self, ROCK_TOP, WIDE_EYE};
use super::tank::{BACK, GLASS, HALF, HIGH};
use super::{stood, Feet, Pose, Turtle, NEAR};
use crate::content::planets::PlanetKind;
use crate::messages::Sfx;
use crate::mixer::Cue;
use crate::save::MetaSave;
use crate::scenery::kit::{put, turn_x, turn_y, turn_z};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// One of the five.
pub struct Shot {
    /// How long it is, dark to dark.
    pub secs: f32,
    /// What is said (`script.json`), and when.
    pub line: (&'static str, f32),
}

/// One for each row of the road that has a door to another world.
pub const TABLE: [Shot; 5] = [
    Shot { secs: 7.8, line: ("shot_moon", 1.65) },
    Shot { secs: 7.4, line: ("shot_mars", 3.75) },
    Shot { secs: 6.8, line: ("shot_pebble", 2.7) },
    Shot { secs: 6.8, line: ("shot_brrrr", 3.5) },
    // ("four seconds of nothing": this is the one that is longer than the others, because of them)
    Shot { secs: 8.4, line: ("shot_dark", 4.9) },
];

/// How long the television is on after this door.
pub fn secs(door: usize) -> f32 {
    TABLE.get(door).map_or(0.0, |s| s.secs)
}

/// Which take of it he gets who goes through that door for the so many-th time: as written, twice; then
/// each of the others, and as written again.
pub fn take(times: u32) -> u8 {
    if times < 3 { 0 } else { [1, 2, 3, 0][(times as usize - 3) % 4] }
}

/// How he has left the tank. He never does anything while somebody is looking, and nobody has mentioned
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Left {
    #[default]
    AtFirst,
    /// The rock is on the other side. There is a furrow in the gravel.
    Moved,
    /// It is at the wall.
    AtTheWall,
    /// He is not there.
    Gone,
}

impl Left {
    /// Going by what has been seen of him. (Whoever has been Home is telling it, and tells it from the
    /// beginning.)
    pub fn of(save: &MetaSave) -> Self {
        let seen = |w: PlanetKind| save.counters.doors.get(&w).is_some_and(|n| *n > 0);
        match () {
            _ if save.counters.behind(PlanetKind::Home) => Left::AtFirst,
            _ if seen(PlanetKind::DarkMoon) => Left::Gone,
            _ if seen(PlanetKind::Brrrr9) => Left::AtTheWall,
            _ if seen(PlanetKind::Pebble) => Left::Moved,
            _ => Left::AtFirst,
        }
    }

    /// Where his rock is, then.
    pub fn rock(self) -> f32 {
        match self {
            Left::AtFirst => -1.40,
            Left::Moved => 1.16,
            Left::AtTheWall | Left::Gone => HALF - props::ROCK_HALF - 0.02,
        }
    }

    /// Where he starts from of an evening, and where he comes to the glass: round the rock.
    pub fn walk(self) -> (Vec3, Vec3) {
        match self {
            Left::Moved => (Vec3::new(-0.14, 0.0, -1.05), NEAR.with_x(-0.14)),
            _ => (super::FAR, NEAR),
        }
    }
}

/// As deep in the tank as his rock is, wherever it is.
pub const ROCK_Z: f32 = -0.60;

/// Where everything stands as the picture comes on.
pub struct Staging {
    pub eye: Vec3,
    pub aim: Vec3,
    /// Degrees, from top to bottom.
    pub fov: f32,
    /// Where the lamp is, and what it is on.
    pub lamp: (Vec3, Vec3),
    pub him: Option<Transform>,
    /// Whose picture has the hall in it.
    pub hall: bool,
    pub left: Left,
}

/// The lamp: over his left shoulder and a little our side of him, so that it is on his face.
const LAMP: (Vec3, Vec3) = (Vec3::new(1.75, 3.5, 2.5), Vec3::new(-0.1, 0.1, -0.6));

/// The picture on the title, and all night.
pub fn at_night(left: Left) -> Staging {
    Staging {
        eye: Vec3::new(0.12, 1.22, 4.25),
        aim: Vec3::new(0.0, 0.70, 0.0),
        fov: 34.0,
        lamp: LAMP,
        him: (left != Left::Gone).then(|| Transform::from_translation(left.walk().0)),
        hall: false,
        left,
    }
}

/// Which way the wide one looks: the window at one end of the picture, the front door at the other.
fn wide() -> Vec3 {
    WIDE_EYE + Vec3::new(11.5f32.to_radians().sin(), -0.052, -11.5f32.to_radians().cos())
}

pub fn stage(door: usize) -> Staging {
    let facing = |at: Vec3, yaw: f32| Some(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)));
    match door {
        0 => Staging { eye: WIDE_EYE, aim: wide(), fov: 41.0, him: facing(HERE, DOORWARDS), hall: true, ..at_night(Left::AtFirst) },
        1 => Staging { eye: Vec3::new(0.12, 1.14, 4.75), aim: Vec3::new(0.06, 0.70, 0.0), him: facing(Vec3::new(-0.20, 0.0, -1.32), 0.0), ..at_night(Left::AtFirst) },
        2 => Staging { eye: Vec3::new(0.02, 1.00, 4.35), aim: Vec3::new(-0.10, 0.62, -0.6), fov: 33.0, him: facing(Vec3::new(ROCK_FROM - 1.70, 0.0, ROCK_Z), FRAC_PI_2), ..at_night(Left::Moved) },
        // (as high as the slit between the rim and the lid: that is where his face is)
        3 => Staging {
            eye: Vec3::new(0.55, 2.74, 5.0),
            aim: Vec3::new(1.62, 1.84, -0.6),
            fov: 37.0,
            lamp: (Vec3::new(1.2, 3.9, 3.4), Vec3::new(1.7, 1.7, -0.6)),
            him: facing(Vec3::new(ON_TOP, ROCK_TOP, ROCK_Z), FRAC_PI_2),
            hall: true,
            left: Left::AtTheWall,
        },
        _ => Staging { eye: WIDE_EYE, aim: wide(), fov: 41.0, him: None, hall: true, ..at_night(Left::Gone) },
    }
}

/// The lid: on; propped up on somebody's head; and where it has got to by itself.
pub fn lid_on() -> Transform {
    Transform::from_xyz(0.0, HIGH + 0.085, (GLASS + BACK) * 0.5)
}
/// Lifted at the right, by so many radians.
fn lid_up(by: f32) -> Transform {
    let edge = Vec3::new(-props::LID.x, HIGH + 0.085, (GLASS + BACK) * 0.5);
    let q = Quat::from_rotation_z(by);
    Transform::from_translation(edge + q * Vec3::X * props::LID.x).with_rotation(q)
}
pub fn lid_off() -> Transform {
    put(-1.80, HIGH + 0.24, (GLASS + BACK) * 0.5 - 0.12, turn_y(11.0) * turn_z(12.0))
}

/// Everything there is in a picture, to be put where it belongs in this one.
pub struct Scene<'a> {
    /// Seconds on air, now and a picture ago.
    pub t: f32,
    pub was: f32,
    pub take: u8,
    pub him: Option<(&'a mut Turtle, &'a mut Transform)>,
    /// Where the rock is, along the tank, and how far it has been tipped.
    pub rock: (f32, f32),
    pub lid: Transform,
    /// The salad in his beak, and how it hangs.
    pub salad: Option<f32>,
    /// The hand, if there is one.
    pub hand: Option<Transform>,
    /// How far the flap in the front door is open (radians).
    pub flap: f32,
    /// Somebody is out there: how far along the round window they are (-1 to 1).
    pub passer: Option<f32>,
    /// A torch: what it is on, and how bright.
    pub torch: Option<(Vec3, f32)>,
    /// How much of the picture has gone.
    pub lost: f32,
    /// Somebody has touched the glass: how hard.
    pub jolt: f32,
    pub cues: Vec<Cue>,
    pub says: Option<&'static str>,
}

impl Scene<'_> {
    fn past(&self, t: f32) -> bool {
        self.was < t && self.t >= t
    }
    fn cue(&mut self, sfx: Sfx, db: f32, pitch: f32) {
        self.cues.push(Cue { db, pitch, ..Cue::new(sfx) });
    }
    /// 0 until `a`, 1 from `b`, and no corners.
    fn ease(&self, a: f32, b: f32) -> f32 {
        ease(self.t, a, b)
    }
    fn between(&self, a: f32, b: f32) -> bool {
        (a..b).contains(&self.t)
    }
    /// His head meets the glass at `hit`: a little back, a thought, and there. Says whether he is at it.
    fn knock(&mut self, hit: f32, gently: f32) -> bool {
        let t = self.t - hit;
        if !(-0.42..0.30).contains(&t) {
            return false;
        }
        if let Some((him, _)) = &mut self.him {
            (him.reach, him.haste) = match t {
                t if t < -0.13 => (-0.40 * gently, 2.4),
                t if t < 0.05 => (0.95, 7.0),
                _ => (-0.10, 2.6),
            };
            // (down and forward: a neck like his goes up if one only asks it to go further)
            him.look = Vec2::new(0.04, if t < -0.13 { 0.10 } else { -0.16 });
            him.lids = if (-0.05..0.18).contains(&t) { [0.0; 2] } else { [1.1; 2] };
        }
        if self.past(hit) {
            self.jolt = 1.0;
            self.cue(Sfx::Tank, -3.5, 0.0);
        }
        true
    }
    /// A finger does, at each of these.
    fn rap(&mut self, at: &[f32], pressed: &mut f32) {
        for a in at {
            if self.past(*a) {
                self.jolt = self.jolt.max(0.34);
                self.cue(Sfx::Tank, -8.5, 7.0);
            }
            // (a finger is quicker than a head)
            let t = self.t - a;
            if (-0.13..0.10).contains(&t) {
                *pressed = pressed.max(1.0 - (t.abs() / if t < 0.0 { 0.13 } else { 0.10 }).powi(2));
            }
        }
    }
}

fn ease(t: f32, a: f32, b: f32) -> f32 {
    let q = ((t - a) / (b - a)).clamp(0.0, 1.0);
    q * q * (3.0 - 2.0 * q)
}

/// The picture of this moment. Everything in it goes by the seconds on air, so a machine that has slept
/// for half of it is in the right place when it wakes.
pub fn play(door: usize, s: &mut Scene) {
    // snow, and then there he is. The first time of all it takes its time
    let clears = if door == 0 { (0.85, 1.75) } else { (0.30, 0.85) };
    s.lost = 1.0 - s.ease(clears.0, clears.1);
    // the clock over the sink
    for i in 1..10 {
        if s.past(i as f32 - 0.35) {
            s.cues.push(Cue { db: if door == 4 { 3.0 } else { 0.0 }, take: Some(i % 2), ..Cue::new(Sfx::KitchenClock) });
        }
    }
    let (line, at) = TABLE[door.min(4)].line;
    // (every other time she has nothing to say about it. Except from the next room)
    if s.past(at) && (matches!(s.take, 0 | 2) || door == 4) {
        s.says = Some(line);
    }
    match door {
        0 => the_door(s),
        1 => a_question(s),
        2 => the_rock(s),
        3 => nothing_at_all(s),
        _ => nobody(s),
    }
}

// ------------------------------------------------------------------ the Moon

/// Where he sits, and which way that is: down the hall, or near enough for a neck like his.
const HERE: Vec3 = Vec3::new(0.22, 0.0, -0.50);
const DOORWARDS: f32 = 1.86;
/// From there to our faces.
const US: Vec2 = Vec2::new(-1.72, 0.10);

fn the_door(s: &mut Scene) {
    // (the click he hears is hers: she has just picked up)
    let (turn, listens) = (s.ease(2.35, 4.1), s.ease(1.62, 1.8) * (1.0 - s.ease(2.2, 2.6)));
    let take = s.take;
    s.passer = (take == 2).then(|| (s.t - 3.3) / 0.75);
    let (blink, t) = (s.past(5.15), s.t);
    let Some((him, _)) = &mut s.him else { return };
    let door = Vec2::new(0.34, 0.10);
    (him.reach, him.haste) = (0.55, 0.75);
    him.lids = [1.05; 2];
    match take {
        // he has been looking at us all along; and then, once more, at the door
        1 => {
            him.look = if t < 2.0 { US } else { US.lerp(door, ease(t, 2.0, 3.4) * (1.0 - ease(t, 4.9, 6.2))) };
            him.reach = 0.35;
        }
        // somebody goes past the window. It is only somebody going past
        2 => {
            him.look = door.lerp(US, ease(t, 5.0, 6.3));
            (him.reach, him.lids) = if (2.5..4.4).contains(&t) { (1.0, [1.5; 2]) } else { (0.45, [1.0; 2]) };
        }
        // he does not sleep like someone who trusts the room
        3 => {
            let up = ease(t, 1.7, 2.1);
            him.look = Vec2::new(0.1, -0.30).lerp(US, ease(t, 2.6, 4.3));
            him.reach = -0.45 + 0.8 * up;
            him.lids = [up, (0.45 * (1.0 - up)).max(ease(t, 2.3, 2.6))];
        }
        // a click. An ear is not what he has, but one sees it
        _ => {
            him.look = door.lerp(US, turn) + Vec2::new(0.0, 0.05 * listens);
            him.reach = 0.55 - 0.35 * listens - 0.20 * turn;
            him.lids = [1.05 + 0.30 * listens; 2];
        }
    }
    if blink && take != 2 {
        him.slow_blink();
    }
}

// ------------------------------------------------------------------ Mars

/// Where he comes to the glass, a little to one side: it takes two.
const ASIDE: Vec3 = Vec3::new(-0.36, 0.0, NEAR.z);

fn a_question(s: &mut Scene) {
    if let Some((him, tf)) = &mut s.him {
        if s.was <= 0.25 && s.t > 0.25 {
            him.quick = 1.72;
            him.walk(tf, ASIDE, 0.0, 6);
        }
        // up, into the camera; and later at what is beside him
        (him.look, him.reach, him.haste) = (Vec2::new(0.10, 0.17), 0.0, 1.0);
        him.lids = [1.16; 2];
        him.tilt = 0.0;
    }
    // he, she, he
    let (first, hers, his): (&[f32], &[f32], &[f32]) = match s.take {
        1 => (&[3.62], &[4.45, 4.71, 4.845, 4.98, 5.24], &[5.90, 6.32]),
        3 => (&[3.62], &[4.72], &[6.05]),
        _ => (&[3.62], &[4.62, 4.86], &[5.62, 6.12]),
    };
    let bitten = s.take == 3;
    let mut busy = false;
    for hit in first.iter().chain(his) {
        busy |= s.knock(*hit, if *hit > 6.0 { 0.6 } else { 1.0 });
    }
    // the hand: here, a finger's breadth from the glass, and there
    let come = s.ease(3.95, 4.42) * (1.0 - if bitten { s.ease(6.06, 6.22) } else { 0.0 });
    let mut press = 0.0;
    s.rap(hers, &mut press);
    let wait = 0.012 * (s.t * 2.1).sin();
    let at = Vec3::new(0.21 + 1.55 * (1.0 - come), 0.70 - 0.42 * (1.0 - come) + wait, GLASS + 0.035 + 0.075 * (1.0 - press) + 0.25 * (1.0 - come));
    s.hand = (come > 0.0).then(|| Transform::from_translation(at).with_rotation(turn_y(-24.0) * turn_z(3.0 + 3.0 * press)).with_scale(Vec3::splat(0.66)));
    if busy {
        return;
    }
    let (t, last) = (s.t, his[his.len() - 1]);
    if let Some((him, _)) = &mut s.him {
        // there is a finger on his window
        let sees = ease(t, 4.25, 4.6);
        him.look = him.look.lerp(Vec2::new(0.62, 0.06), sees * (1.0 - ease(t, 5.0, 5.3) * 0.75));
        him.tilt = 0.17 * ease(t, 4.95, 5.35) * (1.0 - ease(t, 5.4, 5.6));
        if t > last + 0.3 {
            him.look = Vec2::new(0.30, 0.16);
            him.tilt = -0.12;
        }
        if bitten && t > 5.1 {
            // he has been thinking about that finger
            (him.look, him.lids) = (Vec2::new(0.62, 0.06), [0.72; 2]);
        }
    }
}

// ------------------------------------------------------------------ Pebble

/// Where the rock is when we come in, and how far it gets.
const ROCK_FROM: f32 = 0.74;
const SHOVE: [f32; 2] = [0.11, 0.16];

/// Leaning into something, so far forward (units): his feet stay where they are.
fn leaning(by: f32, crouch: f32) -> Pose {
    let mut feet: Feet = std::array::from_fn(|i| (stood(i), 0.0));
    feet[2].0.z -= 0.10;
    feet[3].0.z -= 0.05;
    let body = Transform::from_xyz(0.0, -0.055 * crouch, by).with_rotation(Quat::from_rotation_x(0.085 * crouch));
    Pose { body, feet }
}

fn the_rock(s: &mut Scene) {
    // two goes. He rests
    let goes = [(0.55f32, 1.75f32), (2.75, 4.30)];
    let push: Vec<f32> = goes.iter().map(|(a, b)| s.ease(a + (b - a) * 0.30, *b)).collect();
    let mut x = ROCK_FROM + SHOVE[0] * push[0] + SHOVE[1] * push[1];
    if s.take == 1 {
        // it does not care for the new place
        x -= 0.075 * s.ease(4.95, 5.25);
    }
    // (stone does not slide, it stutters)
    let moving = goes.iter().any(|(a, b)| s.between(a + (b - a) * 0.34, b - 0.06));
    s.rock = (x + if moving { 0.006 * (s.t * 61.0).sin() } else { 0.0 }, if moving { -0.018 + 0.008 * (s.t * 47.0).sin() } else { 0.0 });
    for (i, (a, b)) in goes.iter().enumerate() {
        if s.past(a + (b - a) * 0.32) {
            s.cue(Sfx::Gravel, i as f32 * 1.5, -1.0 * i as f32);
        }
    }
    if s.take == 1 && s.past(4.97) {
        s.cue(Sfx::Gravel, -7.0, 3.0);
    }
    let (t, take, blink) = (s.t, s.take, s.past(5.75));
    let Some((him, tf)) = &mut s.him else { return };
    // he leans in, holds it, and comes up again; the last of it he takes a step after
    let lean: f32 = goes.iter().map(|(a, b)| ease(t, *a, a + (b - a) * 0.36) * (1.0 - ease(t, b + 0.06, b + 0.50))).sum();
    let gone = SHOVE[0] * push[0] * ease(t, 1.85, 2.4) + SHOVE[1] * push[1] * 0.0;
    let into = push.iter().zip(SHOVE).map(|(p, s)| p * s).sum::<f32>() - gone;
    tf.translation = Vec3::new(ROCK_FROM - 1.70 + gone, 0.0, ROCK_Z);
    let rests = ease(t, 4.75, 5.15);
    let shake = if moving { 0.006 * (t * 53.0).sin() } else { 0.0 };
    let mut pose = leaning((0.07 * lean + into) * (1.0 - rests) + shake, lean);
    // (sat down: everything that was holding him up lets go of him)
    pose.body.translation.y -= 0.115 * rests;
    him.pose = Some(pose);
    (him.look, him.reach, him.haste, him.tilt) = (Vec2::new(0.0, -0.24 + 0.10 * (1.0 - lean)), 0.10, 2.0, 0.0);
    him.lids = [if lean > 0.6 { 0.30 } else { 1.0 }; 2];
    if t > 4.35 {
        // and who is that
        let sees = ease(t, 5.0, 5.35);
        (him.reach, him.haste) = (-0.20, 1.35);
        him.look = Vec2::new(0.0, 0.02).lerp(Vec2::new(-1.42, 0.13), sees);
        him.lids = [1.0 + 0.15 * sees; 2];
        match take {
            // he was only looking at the castle
            2 if t > 5.9 => (him.look, him.haste) = (Vec2::new(1.25, 0.30), 2.6),
            // it was not here just now
            1 if t < 6.1 => (him.look, him.lids) = (Vec2::new(0.0, -0.16), [1.35; 2]),
            3 => him.tilt = 0.20 * sees,
            _ => {}
        }
    }
    if blink && take != 2 {
        him.slow_blink();
    }
}

// ------------------------------------------------------------------ Brrrr-9

/// Where he stands on the rock.
const ON_TOP: f32 = 1.60;

/// Up on two legs, his front feet over the rim. `up` is how far he has got, `slip` is one hind foot.
fn climbing(up: f32, slip: f32) -> Pose {
    let wall = HALF - ON_TOP;
    let rim = HIGH + 0.085 - ROCK_TOP;
    let body = Transform::from_xyz(0.0, 0.72 + 0.15 * up, wall + 0.02).with_rotation(turn_x(-68.0 - 8.0 * up));
    let hind = |side: f32, slip: f32| (Vec3::new(side * 0.50, -0.34 * slip, -0.02 - 0.16 * slip), 0.0);
    Pose { body, feet: [(Vec3::new(0.40, rim, wall + 0.09), 0.0), (Vec3::new(-0.40, rim, wall + 0.09), 0.0), hind(1.0, 0.0), hind(-1.0, slip)] }
}

fn nothing_at_all(s: &mut Scene) {
    /// He sees that he is being watched.
    const SEEN: f32 = 2.42;
    let chews: &[f32] = &[0.45, 0.95, 1.45, 1.95];
    let last = 5.75;
    for c in chews.iter().chain([&last]) {
        if s.past(*c) && !(s.take == 1 && *c == last) {
            s.cue(Sfx::Munch, if *c == last { -3.0 } else { 0.0 }, if *c == last { -2.0 } else { 0.0 });
        }
    }
    // one hind foot is looking for something to stand on
    let slip = if s.take == 1 { (0.5 - 0.5 * ((s.t - 1.0) * 9.0).cos()) * if s.between(1.0, SEEN) { 1.0 } else { 0.0 } } else { 0.0 };
    if s.take == 1 && (s.past(1.18) || s.past(1.88)) {
        s.cue(Sfx::Gravel, -9.0, 9.0);
    }
    let jaw = |t: f32| if t < SEEN { (t * 2.0 * PI / 0.5).sin().max(0.0) } else { (1.0 - ((t - last) / 0.28).abs()).max(0.0) * 0.8 };
    let chewing = if s.take == 1 && s.t > SEEN { 0.0 } else { jaw(s.t) };
    s.salad = Some(0.20 * chewing + 0.05 * (s.t * 1.3).sin() * if s.t < SEEN { 1.0 } else { 0.25 });
    // the lid is on his head, and he would rather nobody said anything about that either
    let slides = if s.take == 2 { s.ease(4.55, 4.72) } else { 0.0 };
    s.lid = lid_up(0.118 + 0.006 * chewing - 0.040 * slides);
    if s.take == 2 && s.past(4.70) {
        s.cue(Sfx::Flap, 2.0, 5.0);
    }
    let (t, take) = (s.t, s.take);
    let Some((him, tf)) = &mut s.him else { return };
    tf.translation = Vec3::new(ON_TOP, ROCK_TOP, ROCK_Z);
    him.pose = Some(climbing(1.0 - 0.35 * slip, slip));
    let sees = ease(t, SEEN, SEEN + 0.42);
    him.look = Vec2::new(-0.10, 0.02 + 0.05 * chewing).lerp(Vec2::new(-1.40, -0.02 + 0.04 * chewing), sees);
    (him.reach, him.haste) = (0.95 - 0.12 * slides, 2.6);
    him.tilt = 0.0;
    // round, and not one of them moves
    him.lids = [1.0 + 0.62 * sees; 2];
    if take == 2 && t > 4.72 {
        him.lids = [1.0; 2];
    }
    if sees > 0.0 {
        him.no_blinking();
    }
}

// ------------------------------------------------------------------ the Dark Moon

fn nobody(s: &mut Scene) {
    s.lid = lid_off();
    // somebody went through there a moment ago, and it was not the cat
    const LAP: f32 = 1.12;
    let swing = 1.05 * (-s.t * 0.52).exp();
    s.flap = swing * (s.t * 2.0 * PI / LAP).cos();
    for i in 0..8 {
        let at = LAP * (0.25 + 0.5 * i as f32);
        if at > 0.4 && s.past(at) {
            s.cue(Sfx::Flap, -5.0 - 3.6 * at, 0.0);
        }
    }
    if s.take == 1 || s.take == 3 {
        // she has found the torch: along the counter, over the very thing she is looking for, and on
        let way = [Vec3::new(-1.4, 0.4, -1.2), Vec3::new(0.2, 0.2, -0.6), Vec3::new(1.4, 0.9, -0.6), Vec3::new(3.2, -0.4, -1.0), Vec3::new(3.3, 1.2, -4.7), Vec3::new(0.6, 2.4, -4.7)];
        let q = ((s.t - 5.4) / 2.0).clamp(0.0, 0.999) * (way.len() - 1) as f32;
        let i = q as usize;
        s.torch = Some((way[i].lerp(way[i + 1], ease(q.fract(), 0.0, 1.0)), s.ease(5.3, 5.45) * (1.0 - s.ease(7.45, 7.6))));
    }
}

/// They fit between two worlds, and what is said fits into them.
pub fn self_check() -> Result<(), String> {
    use crate::content::journey;
    for (door, shot) in TABLE.iter().enumerate() {
        let part = crate::voice::script().iter().find(|p| p.id == shot.line.0).ok_or(format!("nobody has written '{}'", shot.line.0))?;
        let long = 0.9 + 0.058 * part.text.len() as f32;
        if shot.line.1 + long > shot.secs {
            return Err(format!("the television is off before '{}' has been said ({:.1} s of {:.1})", part.text, shot.line.1 + long, shot.secs));
        }
        if !(5.0..=9.0).contains(&shot.secs) {
            return Err(format!("the shot after {:?} is {} s", journey::stop(door).world, shot.secs));
        }
    }
    if [journey::HOME, journey::CAMP].iter().any(|d| secs(*d) != 0.0) {
        return Err("there is something on after the last door".into());
    }
    let takes: Vec<u8> = (1..=7).map(take).collect();
    if takes != [0, 0, 1, 2, 3, 0, 1] {
        return Err(format!("the takes come as {takes:?}"));
    }
    // how he leaves the tank goes by the doors, and is over when he is home
    let mut save = MetaSave::default();
    let mut seen = vec![Left::of(&save)];
    for w in journey::STOPS[..=journey::HOME].iter().map(|s| s.world) {
        save.counters.doors.insert(w, 1);
        if w == PlanetKind::Home {
            save.counters.beaten.insert(w, 1);
        }
        seen.push(Left::of(&save));
    }
    if seen != [Left::AtFirst, Left::AtFirst, Left::AtFirst, Left::Moved, Left::AtTheWall, Left::Gone, Left::AtFirst] {
        return Err(format!("he leaves the tank as {seen:?}"));
    }
    Ok(())
}
