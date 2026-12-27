//! THE ORDER OF THINGS, as time and nothing else: how far the evening has got, and what follows from
//! that. (`docs/ACT_THREE.md` §7.) The host counts, the run's snapshot says how far (`Told`), every
//! machine counts on by itself from there, and whatever is seen or heard at Home is a pure function
//! of what stands here. So nobody's evening can be a different one from his friend's.
//!
//! 1. [`Act::Walk`]: he has just come through the door. There is a house round it.
//! 2. [`Act::Window`]: somebody has looked in at the kitchen window.
//! 3. [`Act::Comes`]: something red has set out.
//! 4. [`Act::Lies`]: somebody has lain down for it. From here on everything happens by itself.
//! 5. [`Act::Dark`]: it was the last note, and in tune. Black, two words, and the way up.
//! 6. [`Act::Over`]: the run is won.

use crate::sphere;
use crate::turtle::gone;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// A squad.
pub const SQUAD: usize = crate::net::MAX_PLAYERS;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Act {
    #[default]
    Walk,
    Window,
    Comes,
    Lies,
    Dark,
    Over,
}

// ---- at the window, in seconds from his hand on the sill

/// His helmet and the glass meet.
pub const KNOCK: f32 = 1.05;
/// "Yes, yes. He's coming. Don't look at me like that."
pub const YES_YES: f32 = 1.95;
/// Her hand stops where it is,
pub const STOPS: f32 = 5.95;
/// and two seconds go by. "...He left on Tuesday."
pub const TUESDAY: f32 = 7.95;
/// She turns round.
pub const TURNS: (f32, f32) = (10.6, 12.1);
/// "...You're early."
pub const EARLY: f32 = 13.2;
/// She gets up, comes over, and the window goes up.
pub const RISES: (f32, f32) = (16.1, 17.5);
pub const SASH: (f32, f32) = (17.7, 18.25);
/// "He isn't here. He went to meet you."
pub const NOT_HERE: f32 = 18.9;
/// "I told him it's a long way."
pub const LONG_WAY: f32 = 22.5;
/// "He packed a strawberry."
pub const PACKED: f32 = 25.6;
/// He has his legs back.
pub const FREE: f32 = 28.6;

// ---- in the grass, in seconds from lying down

/// "Give him a minute."
pub const A_MINUTE: f32 = 4.6;
/// "...Give him another minute."
pub const ANOTHER: f32 = 12.6;
/// The music box begins, by itself.
pub const TUNE: f32 = 15.4;
/// How long the tune is, up to its last note, which it does not play.
pub const TUNE_LONG: f32 = 56.0;
/// The last note.
pub const BONK: f32 = TUNE + TUNE_LONG;
/// Counted back from it: he has stopped, he puts down what he has carried, he looks at him; and he
/// takes one more step.
pub const STANDS: f32 = BONK - 11.4;
pub const PUTS: (f32, f32) = (BONK - 10.4, BONK - 7.6);
pub const LOOKS: f32 = BONK - 6.8;
pub const STEPS: f32 = BONK - 1.15;
/// For somebody who has been here before and will not wait: all of beat nine but the end of it.
pub const HURRIED: f32 = BONK - 15.0;

// ---- and after it

/// Nothing at all.
pub const ASTRO: f32 = 2.3;
pub const BONK_WORD: f32 = 3.6;
/// The picture comes back, the lens leaves the grass,
pub const RISE: (f32, f32) = (6.6, 21.0);
/// and it is over.
pub const OVER: f32 = 21.4;

// ---- how he walks

/// Metres one of his own units is, out here: he goes through his own flap.
pub const SIZE: f32 = 0.34;
/// Metres a step of his takes him, and how many of them he makes in a second when nobody is looking.
pub const STEP: f32 = 0.36 * SIZE;
pub const EVERY: f32 = 0.92;
/// He keeps up a good pace as long as he is far away.
pub const BRISK: f32 = 2.6;
/// How far off (m, over the ground) he comes over the horizon from.
pub const SETS_OUT: f32 = 17.5;
/// He waits this far off, for somebody to lie down.
pub const WAITS: f32 = 3.8;
/// From how near one can see what it is, and lie down for it.
pub const NEAR: f32 = 7.5;
/// From the middle of whoever lies there to the middle of him, when they meet.
pub const MEET: f32 = 1.18;
/// How far he stops short of that, for the last step.
pub const SHORT: f32 = 0.16;

/// Somebody very slow, on his way.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Him {
    pub dir: Vec3,
    pub way: Vec3,
    /// How many steps he has taken since he came over the horizon.
    pub steps: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Evening {
    pub act: Act,
    /// Seconds into it.
    pub t: f32,
    /// How often somebody has rung and nobody came.
    pub rang: u8,
    /// Who is at the window, or lies in the grass: a bit each.
    pub there: u8,
    /// Who lay down first.
    pub first: u8,
    /// Who has had enough of what he has seen before: a bit each.
    pub enough: u8,
    /// Where he lies who lay down first, and which way he looks.
    pub bed: Option<(Vec3, Vec3)>,
    pub him: Option<Him>,
    /// Where he was, and how many steps he had gone, when somebody lay down.
    pub from: Option<Him>,
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Evening {
    pub fn is_there(&self, id: u8) -> bool {
        self.there & bit(id) != 0
    }

    /// Whoever is at the window has to stay there for as long as this lasts.
    pub fn at_the_window(&self, id: u8) -> bool {
        self.act == Act::Window && self.is_there(id)
    }

    /// He is on his stomach.
    pub fn lies(&self, id: u8) -> bool {
        self.act >= Act::Lies && self.is_there(id)
    }

    /// The end of beat nine: nobody walks any more, and everybody sees the same.
    pub fn closing(&self) -> bool {
        self.act > Act::Lies || (self.act == Act::Lies && self.t > STANDS - 0.6)
    }

    /// The window is up, and she is at it.
    pub fn open(&self) -> f32 {
        match self.act {
            Act::Walk => 0.0,
            Act::Window => smooth(SASH.0, SASH.1, self.t),
            _ => 1.0,
        }
    }

    /// A number that is another one as soon as something has happened (`net::push_run_snapshot`).
    pub fn news(&self) -> u32 {
        self.act as u32 | u32::from(self.there & 15) << 3 | u32::from(self.enough & 15) << 7 | u32::from(self.rang & 1) << 11
    }

    pub fn count(&mut self, dt: f32) {
        self.t += dt;
        if self.act == Act::Lies {
            self.him = self.from.zip(self.bed).map(|(from, bed)| walk(from, bed, self.t));
        }
    }

    /// CLIENT: what the host says about it. Four times a second is no way to count, so his own clock
    /// stands unless it is wrong; and somebody who walks is not put back a step either.
    pub fn told(self, new: Self, radius: f32) -> Self {
        let same = self.act == new.act && (self.t - new.t).abs() < 0.35;
        let him = match (self.him, new.him) {
            (Some(a), Some(b)) if sphere::arc_dist(a.dir, b.dir, radius) < 0.5 && (a.steps - b.steps).abs() < 2.0 => Some(Him { steps: a.steps, ..b }),
            (_, b) => b,
        };
        Self { t: if same { self.t } else { new.t }, him, ..new }
    }
}

pub fn bit(id: u8) -> u8 {
    if (id as usize) < SQUAD { 1 << id } else { 0 }
}

/// The things he stops for between lying down and the last step, as (when, how long): seconds from
/// lying down. The first is a daisy. He has never seen one from the front.
pub const STOPS_FOR: [(f32, f32); 3] = [(6.4, 5.0), (22.0, 4.6), (39.0, 5.0)];

/// Steps he has taken `t` seconds after somebody lay down for him, out of the `n` it takes. (He
/// never stops with a foot in the air.)
fn stepped(n: f32, t: f32) -> f32 {
    let walks = STANDS - STOPS_FOR.iter().map(|s| s.1).sum::<f32>();
    let (mut was, mut done, mut stood) = (0.0, 0.0, 0.0);
    for (at, long) in STOPS_FOR.into_iter().chain([(STANDS, f32::MAX)]) {
        let to = (n * ((at - stood) / walks).min(1.0)).round();
        if t < at {
            return done + (to - done) * ((t - was) / (at - was)).clamp(0.0, 1.0);
        }
        if t < at + long {
            return to;
        }
        (was, done, stood) = (at + long, to, stood + long);
    }
    n
}

/// He stands still just now, for something.
pub fn stopped_for(t: f32) -> Option<(usize, f32)> {
    STOPS_FOR.iter().enumerate().find(|(_, (a, long))| (*a..a + long).contains(&t)).map(|(i, (a, _))| (i, t - a))
}

/// Where he is. A pure function of where he was when somebody lay down and of the seconds since.
/// (Somebody who has only a short way to go takes more time over each step.)
pub fn walk(from: Him, (at, looks): (Vec3, Vec3), t: f32) -> Him {
    let radius = crate::worlds::home::RADIUS;
    let end = sphere::offset_dir(at, looks, MEET + SHORT, radius);
    let far = sphere::arc_dist(from.dir, end, radius);
    let last = smooth(STEPS, BONK - 0.10, t);
    // whole steps, and he ends on the last of them
    let (first, n) = (from.steps.ceil(), (far / STEP).round().max(1.0));
    let s = stepped(n, t);
    // (with whatever foot he had in the air he comes down first)
    let begun = from.steps + (first - from.steps) * (t / 0.6).clamp(0.0, 1.0);
    let k = ((gone(first + s) - gone(first)) / (gone(first + n) - gone(first))).clamp(0.0, 1.0);
    let steps = begun + s + last;
    let on = if far > 1e-3 { sphere::step_toward(from.dir, end, far / radius * k) } else { end };
    let dir = if last > 0.0 { sphere::step_toward(end, at, SHORT / radius * last) } else { on };
    // he looks where he goes, and at the end at him
    let to = (at - dir * at.dot(dir)).normalize_or(from.way);
    let turned = Quat::from_rotation_arc(from.dir, dir) * from.way;
    let way = turned.lerp(to, smooth(0.0, 0.10, k).max(smooth(0.0, 4.0, t) * 0.999)).normalize_or(to);
    Him { dir, way: (way - dir * way.dot(dir)).normalize_or(to), steps }
}

/// Where he goes while nobody lies there yet: over the grass to the nearest of them, round whatever
/// stands in his way. `solid` is (where, how wide).
pub fn come(him: Him, to: Vec3, solid: &[(Vec3, f32)], radius: f32, dt: f32) -> Him {
    let far = sphere::arc_dist(him.dir, to, radius);
    if far <= WAITS && him.steps.fract() < 0.03 {
        return him;
    }
    let mut want = (to - him.dir * to.dot(him.dir)).normalize_or(him.way);
    for (at, wide) in solid {
        let v = *at - him.dir * at.dot(him.dir);
        let away = sphere::arc_dist(*at, him.dir, radius) - wide - 0.45;
        if away < 1.2 && v.dot(want) > 0.0 {
            // along the side of it that is nearer to where he wants to go
            let side = him.dir.cross(v.normalize_or(want));
            let side = if side.dot(want) < 0.0 { -side } else { side };
            want = (want + side * (2.2 * (1.2 - away)).max(0.0) - v.normalize_or(want) * (0.5 - away).max(0.0) * 3.0).normalize_or(side);
        }
    }
    let way = him.way.lerp(want, 1.0 - (-1.6 * dt).exp()).normalize_or(want);
    let pace = 1.0 + (BRISK - 1.0) * smooth(WAITS + 1.5, NEAR + 1.0, far);
    let steps = him.steps + dt / EVERY * pace;
    // (he stops with all of them on the ground)
    let steps = if far <= WAITS { steps.min(him.steps.ceil()) } else { steps };
    let went = gone(steps) - gone(him.steps);
    let dir = sphere::offset_dir(him.dir, way, went * SIZE, radius);
    Him { dir, way: (way - dir * way.dot(dir)).normalize_or(want), steps }
}

/// Does everything come in the right order, and does he get there on the note?
pub fn self_check() -> Result<(), String> {
    let window = [KNOCK, YES_YES, STOPS, TUESDAY, TURNS.0, TURNS.1, EARLY, RISES.0, RISES.1, SASH.0, SASH.1, NOT_HERE, LONG_WAY, PACKED, FREE];
    let grass = [A_MINUTE, ANOTHER, TUNE, STANDS, PUTS.0, PUTS.1, LOOKS, STEPS, BONK];
    let dark = [ASTRO, BONK_WORD, RISE.0, RISE.1, OVER];
    for order in [&window[..], &grass[..], &dark[..]] {
        if order.windows(2).any(|w| w[0] >= w[1]) {
            return Err(format!("Home: things come in the wrong order: {order:?}"));
        }
    }
    let r = crate::worlds::home::RADIUS;
    let at = Vec3::new(0.3, 0.7, -0.4).normalize();
    let looks = sphere::tangent_frame(at).0;
    for far in [2.4f32, 3.0, 5.0, 7.5] {
        let from = Him { dir: sphere::offset_dir(at, (looks + at.cross(looks) * 0.3).normalize(), far, r), way: looks, steps: 31.4 };
        let there = walk(from, (at, looks), BONK);
        let miss = (sphere::arc_dist(there.dir, at, r) - MEET).abs();
        if miss > 0.02 || there.way.dot(-looks) < 0.98 {
            return Err(format!("Home: from {far} m he ends {miss:.2} m off, looking {:.2} his way", there.way.dot(-looks)));
        }
        let before = walk(from, (at, looks), STANDS);
        if (sphere::arc_dist(before.dir, at, r) - MEET - SHORT).abs() > 0.02 {
            return Err(format!("Home: from {far} m he stands {:.2} m off before the last step", sphere::arc_dist(before.dir, at, r)));
        }
        let mut was = walk(from, (at, looks), 0.0);
        for i in 1..=(BONK * 30.0) as u32 {
            let now = walk(from, (at, looks), i as f32 / 30.0);
            let d = sphere::arc_dist(was.dir, now.dir, r);
            if d > 0.03 || now.steps < was.steps - 1e-3 {
                return Err(format!("Home: at {:.1} s he leaps {d:.2} m", i as f32 / 30.0));
            }
            was = now;
        }
    }
    // he finds his way round the house
    let solid = [(Vec3::Y, 2.0)];
    let (from, to) = (sphere::offset_dir(Vec3::Y, Vec3::X, 9.0, r), sphere::offset_dir(Vec3::Y, Vec3::new(-1.0, 0.0, 0.05).normalize(), 8.0, r));
    let mut him = Him { dir: from, way: sphere::tangent_frame(from).0, steps: 0.0 };
    let mut near = f32::MAX;
    for _ in 0..60 * 200 {
        him = come(him, to, &solid, r, 1.0 / 60.0);
        near = near.min(sphere::arc_dist(him.dir, Vec3::Y, r));
    }
    if sphere::arc_dist(him.dir, to, r) > WAITS + 0.3 || near < 2.0 {
        return Err(format!("Home: after three minutes he is {:.1} m off, and went by the house at {near:.1} m", sphere::arc_dist(him.dir, to, r)));
    }
    Ok(())
}
