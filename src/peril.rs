//! What is painted on the ground: where it is going to hurt and how soon, which of them is an
//! elite and of what kind, where to stand to get a friend back up. One hand paints all of it,
//! flat, following the curve of the planet, in the same few strokes, so that it can be learnt
//! once:
//!
//! * DANGER wears the palette's danger colour, which nothing friendly ever does; it has TEETH
//!   along its true edge, so it reads without any colour at all; and it FILLS, from the middle,
//!   until it arrives. When the paint touches the teeth is the moment not to be there.
//! * A blow that comes along the ground is a lane of arrows. While they march, somebody is still
//!   aiming; when they stop, it is too late for him to change his mind.
//! * A good place to stand is a clean hoop.
//! * An elite wears a hoop for everything that is wrong with it, each its own colour and its own
//!   way of being broken up.
//!
//! None of it is an entity. Whatever does the hurting (`enemies::Telegraph` and the rest) says
//! where and when, and this is drawn from that every frame, on every machine with a picture.

use crate::affixes::{hidden, AffixVis, Affixes, GravityWell};
use crate::bestiary::EnemyVis;
use crate::bosses::{Dose, Shape, Threat};
use crate::bits::{hash, lin, Bits, PAINT_RISES, WHITE_HOT};
use crate::config::*;
use crate::content::enemies::Affix;
use crate::enemies::{aim_line, AimLine, Beamer, Buried, CrackDecal, Enemy, Telegraph};
use crate::gimmicks::SporeBurst;
use crate::items::{Singularity, TrailPatch};
use crate::planet::CurrentPlanet;
use crate::run::RunState;
use crate::save::MetaSave;
use crate::sphere;
use crate::techs::{BlinkFlare, SlamWave, BLINK_FLARE_HEIGHT, BLINK_FLARE_SECS};
use bevy::prelude::*;
use rand::Rng;
use std::f32::consts::TAU;

/// The line round everything: what makes red paint show on a red planet.
pub(crate) const INK: Vec3 = Vec3::new(0.018, 0.012, 0.035);
/// Paint in full daylight, and paint that has nearly caught fire.
pub(crate) const BRIGHT: f32 = 1.75;

/// A sheet of paper lying on the planet. A place on it is an angle, and metres from the middle.
pub(crate) struct Paper<'a> {
    planet: &'a CurrentPlanet,
    up: Vec3,
    x: Vec3,
    z: Vec3,
}

impl<'a> Paper<'a> {
    pub(crate) fn at(planet: &'a CurrentPlanet, dir: Vec3) -> Self {
        let (x, z) = sphere::tangent_frame(dir);
        Self { planet, up: dir, x, z }
    }

    pub(crate) fn spot(&self, a: f32, r: f32) -> Vec3 {
        let d = sphere::offset_dir(self.up, self.x * a.cos() + self.z * a.sin(), r.max(0.0), self.planet.radius);
        d * (self.planet.surface(d) + 0.10)
    }

    /// Part of a hoop, from one radius to another and one angle to another.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn slice(&self, b: &mut Bits, (from, to): (f32, f32), (a, c): (f32, f32), col: Vec3, alpha: f32) {
        if to <= from || alpha <= 0.0 {
            return;
        }
        if b.behind_the_world(self.up, to) {
            return;
        }
        let n = ((c - a).abs() / TAU * (12.0 + to * 5.0).min(76.0)).ceil().max(2.0) as usize;
        // a wide one has to follow the ground between its edges as well
        let steps = ((to - from) / 1.8).ceil().clamp(1.0, 5.0) as usize;
        // (a sounding is what a ring costs: a circle between two bands is taken once, and the middle is
        // one place, however many corners meet there)
        let circle = |r: f32| -> Vec<Vec3> {
            if r <= 0.0 { vec![self.spot(0.0, 0.0); n + 1] } else { (0..=n).map(|i| self.spot(a + (c - a) * i as f32 / n as f32, r)).collect() }
        };
        let mut inner = circle(from);
        for k in 1..=steps {
            let outer = circle(from + (to - from) * k as f32 / steps as f32);
            b.floor(inner.iter().zip(&outer).map(|(p, q)| [(*p, col, alpha), (*q, col, alpha)]));
            inner = outer;
        }
    }

    pub(crate) fn hoop(&self, b: &mut Bits, from: f32, to: f32, col: Vec3, alpha: f32) {
        self.slice(b, (from, to), (0.0, TAU), col, alpha);
    }

    /// `n` teeth standing on the circle `r`, `deep` metres toward the middle (or away from it).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn teeth(&self, b: &mut Bits, r: f32, deep: f32, n: usize, turn: f32, col: Vec3, alpha: f32) {
        let half = 0.33 * TAU / n as f32;
        let n = if b.behind_the_world(self.up, r) { 0 } else { n };
        for i in 0..n {
            let a = turn + i as f32 / n as f32 * TAU;
            let tip = self.spot(a, r - deep);
            b.floor([[(self.spot(a - half, r), col, alpha), (self.spot(a + half, r), col, alpha)], [(tip, col, alpha), (tip, col, alpha)]]);
        }
    }

    /// A jagged line out from the middle: (angle, metres) all the way, coming to a point.
    pub(crate) fn crack(&self, b: &mut Bits, way: &[(f32, f32)], width: f32, col: Vec3, alpha: f32) {
        let n = way.len() - 1;
        b.floor(way.iter().enumerate().map(|(i, &(a, r))| {
            let w = 0.5 * width * (1.0 - i as f32 / n as f32);
            let half = w / r.max(0.25);
            [(self.spot(a - half, r), col, alpha), (self.spot(a + half, r), col, alpha)]
        }));
    }
}

/// How the viewer wants it.
#[derive(Clone, Copy)]
pub(crate) struct Taste {
    pub calm: bool,
    pub contrast: bool,
    pub clock: f32,
}

impl Taste {
    pub(crate) fn of(save: &MetaSave, time: &Time) -> Self {
        let a = &save.accessibility;
        Self { calm: a.photosensitive, contrast: a.high_contrast, clock: time.elapsed_secs_wrapped() }
    }
}

/// Whether danger paint at `up` wants a pale line round it, and not an inky one: for whoever asks for
/// outlines, always. And at night for whoever's danger is a dark colour: navy blue on a navy blue
/// night is a warning nobody gets, and there are blows that only ever fall there (`neighbours::gnome`).
fn pale(b: &Bits, up: Vec3, contrast: bool) -> bool {
    let dark = b.danger.dot(Vec3::new(0.2126, 0.7152, 0.0722)) < 0.15;
    contrast || dark && b.sun.is_some_and(|s| s.is_night(up))
}

/// The hoop round something that is going to hurt: `r` metres is where it stops, `hole` where it
/// starts, `t` runs from 0 to 1 when it lands, `left` seconds from now.
#[allow(clippy::too_many_arguments)]
fn target(b: &mut Bits, on: &Paper, r: f32, hole: f32, t: f32, left: f32, bite: f32, taste: &Taste) {
    let (hot, deep) = (b.danger * BRIGHT, b.danger * 1.05);
    let line = 0.10 + 0.012 * r;
    let edge = hole + (r - hole) * t;
    // the last moment before it lands, everything in it goes white
    let last = if taste.calm { 0.0 } else { (1.0 - left / 0.13).clamp(0.0, 1.0) };
    let (wash, coat, thick) = (0.17, deep.lerp(hot, 0.35).lerp(WHITE_HOT * 1.3, 0.6 * last), 0.42 + 0.45 * last);
    if t < 1.0 {
        on.hoop(b, hole, r, deep, wash);
        on.hoop(b, hole, edge, coat, thick);
    } else {
        // (full, as over a cap that has gone off, the two are one: the same paint, laid once)
        let both = 1.0 - (1.0 - wash) * (1.0 - thick);
        on.hoop(b, hole, r, (coat * thick + deep * (wash * (1.0 - thick))) / both, both);
    }
    if edge > hole + 0.12 && t < 0.97 {
        on.hoop(b, edge - 0.09, edge, hot.lerp(WHITE_HOT, 0.35), 0.95);
    }
    let (rim, ink, thick) = if pale(b, on.up, taste.contrast) { (hot, Vec3::ONE * 1.6, 0.15) } else { (hot, INK, 0.075) };
    let turn = if taste.calm { 0.0 } else { taste.clock * 0.35 };
    let teeth = |r: f32| (r * 5.0).round().max(8.0) as usize;
    let deep = (0.26 + 0.035 * r) * bite;
    on.hoop(b, r, r + thick, ink, 0.80);
    on.teeth(b, r - line * 0.5, deep, teeth(r), turn, rim, 1.0);
    on.hoop(b, r - line, r, rim, 1.0);
    if hole > 0.0 {
        on.hoop(b, hole - thick, hole, ink, 0.80);
        on.teeth(b, hole + line * 0.5, -deep, teeth(hole), -turn, rim, 1.0);
        on.hoop(b, hole, hole + line, rim, 1.0);
    }
}

/// How far the teeth stick out: they chatter, faster and faster (never faster than three a
/// second for somebody who has asked for that).
fn bite(t: f32, whole: f32, calm: bool) -> f32 {
    let (f0, f1) = if calm { (TELEGRAPH_PULSE_HZ.0.min(TELEGRAPH_PULSE_HZ_PHOTO), TELEGRAPH_PULSE_HZ_PHOTO) } else { TELEGRAPH_PULSE_HZ };
    let phase = TAU * whole * (f0 * t + (f1 - f0) * t * t * 0.5);
    1.0 + 0.40 * phase.sin()
}

/// Every blow that has been announced.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn danger(
    time: Res<Time>,
    save: Res<MetaSave>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    blows: Query<&Telegraph>,
    lines: Query<&AimLine>,
    shooters: Query<(&Enemy, &Beamer)>,
    cracks: Query<&CrackDecal>,
    spores: Query<&SporeBurst>,
    wells: Query<&GravityWell>,
) {
    let Some(planet) = planet else { return };
    let b = &mut *bits;
    let taste = Taste::of(&save, &time);
    for tg in &blows {
        let on = Paper::at(&planet, tg.dir);
        let t = 1.0 - (tg.timer / tg.max).clamp(0.0, 1.0);
        if tg.radius <= 0.0 {
            // only something breaking the surface
            on.hoop(b, 0.35 + 0.9 * t, 0.62 + 0.9 * t, b.danger * BRIGHT, 1.0 - t);
            continue;
        }
        let hole = if tg.ring { tg.radius * SLAM_SAFE_FRACTION } else { 0.0 };
        target(b, &on, tg.radius, hole, t, tg.timer, bite(t, tg.max, taste.calm), &taste);
    }
    for line in &lines {
        let Ok((e, shot)) = shooters.get(line.owner) else { continue };
        if shot.aim == Vec3::ZERO {
            continue;
        }
        let (long, secs, lock) = aim_line(e.kind);
        lane(b, &planet, e.dir, shot.aim, 0.9 * e.scale, long, 1.0 - (shot.charging / secs).clamp(0.0, 1.0), shot.charging <= lock, line.march, &taste);
    }
    for c in &cracks {
        let on = Paper::at(&planet, c.dir);
        let t = 1.0 - (c.timer / c.max).clamp(0.0, 1.0);
        target(b, &on, BURROW_ERUPT_RADIUS, 0.0, t, c.timer, bite(t, c.max, taste.calm), &taste);
        // the ground gives way before anybody comes up through it
        let reach = BURROW_ERUPT_RADIUS * (0.25 + 0.75 * (1.0 - (1.0 - t) * (1.0 - t)));
        let spin = (c.dir.x * 37.13 + c.dir.y * 11.7 + c.dir.z * 91.71).fract().abs() * TAU;
        for i in 0..7u32 {
            let own = |k: u32| hash(i * 31 + 7, k);
            let a = spin + (i as f32 + 0.5 * own(0)) / 7.0 * TAU;
            let far = reach * (0.66 + 0.34 * own(1));
            let mut way = [(a, 0.0); 6];
            for (k, w) in way.iter_mut().enumerate().skip(1) {
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                *w = (a + side * (0.10 + 0.20 * own(k as u32 + 2)), far * k as f32 / 5.0);
            }
            on.crack(b, &way, 0.46, INK, 0.92);
            on.crack(b, &way, 0.18, b.danger * BRIGHT, 0.95);
        }
    }
    // (the fuse is a telegraph like any other; what comes out of it hangs about)
    for (s, since) in spores.iter().filter_map(|s| s.since_pop().filter(|t| *t < SPORE_CLOUD_SECS).map(|t| (s, t))) {
        let k = (since / 0.35).min(1.0) * ((SPORE_CLOUD_SECS - since) / 0.6).min(1.0);
        target(b, &Paper::at(&planet, s.dir), SPORE_CLOUD_RADIUS * k.max(0.05), 0.0, 1.0, 1.0, 1.0, &taste);
    }
    for w in &wells {
        let on = Paper::at(&planet, w.dir);
        let k = (w.left / 0.5).min(1.0) * ((w.max - w.left) / 0.25).min(1.0);
        let col = lin(Affix::Leaden.def().aura);
        whirl(b, &on, LEADEN_WELL_RADIUS * k, LEADEN_WELL_CORE * k, 3, (w.max - w.left) * 2.4, col * 1.3, 0.62);
        on.hoop(b, LEADEN_WELL_RADIUS * k - 0.12, LEADEN_WELL_RADIUS * k, col * 1.5, 0.8);
        // it pulls everywhere, but it crushes in the middle
        target(b, &on, LEADEN_WELL_CORE * k, 0.0, 1.0, 1.0, bite(1.0 - w.left / w.max, w.max, true), &taste);
    }
}

/// Where a shot is going to go: arrows down the way of it.
#[allow(clippy::too_many_arguments)]
fn lane(b: &mut Bits, planet: &CurrentPlanet, from: Vec3, aim: Vec3, start: f32, long: f32, charge: f32, locked: bool, march: f32, taste: &Taste) {
    let across = from.cross(aim).normalize_or(Vec3::X);
    let spot = |along: f32, side: f32| {
        let d = (sphere::offset_dir(from, aim, along, planet.radius) + across * side / planet.radius).normalize();
        d * (planet.surface(d) + 0.12)
    };
    let (hot, deep) = (b.danger * BRIGHT, b.danger * 1.05);
    let half = if locked { 0.62 } else { 0.30 + 0.22 * charge };
    let fade = |along: f32| ((long - along) / (0.3 * long)).clamp(0.0, 1.0);
    // the lane itself, once it is settled
    let rows = 20;
    if locked || taste.contrast {
        let wash = if locked { 0.46 } else { 0.16 };
        b.floor((0..=rows).map(|i| {
            let at = start + (long - start) * i as f32 / rows as f32;
            [(spot(at, -half), deep, wash * fade(at)), (spot(at, half), deep, wash * fade(at))]
        }));
        for side in [-1.0, 1.0] {
            let (ink, col) = if pale(b, from, taste.contrast) { (Vec3::ONE * 1.6, hot) } else { (INK, hot) };
            for (inner, outer, c) in [(half, half + 0.08, ink), (half - 0.09, half, col)] {
                b.floor((0..=rows).map(|i| {
                    let at = start + (long - start) * i as f32 / rows as f32;
                    [(spot(at, side * inner), c, 0.9 * fade(at)), (spot(at, side * outer), c, 0.9 * fade(at))]
                }));
            }
        }
    }
    // the arrows
    let gap = long / AIM_DASHES as f32;
    let (wide, thick) = (half * if locked { 0.62 } else { 1.0 }, if locked { 0.42 } else { 0.26 });
    for i in 0..AIM_DASHES {
        let at = start + (i as f32 + march) * gap;
        if at + wide > long {
            break;
        }
        let alpha = fade(at) * if locked { 1.0 } else { 0.55 + 0.45 * charge };
        for (grow, col, k) in [(0.07, INK, 0.75), (0.0, hot, 1.0)] {
            let row = |side: f32| {
                let back = at - side.abs() * wide * 0.8;
                [(spot(back - grow, side * (wide + grow)), col, k * alpha), (spot(back + thick + grow, side * (wide + grow)), col, k * alpha)]
            };
            b.floor([row(-1.0), row(0.0), row(1.0)]);
        }
    }
}

/// The reach of somebody who breathes IN (`neighbours::vacuum`): a fan of ground, `half` radians to
/// either side of `way`, from `near` to `far` metres. It fills while he fills his lungs (`t`, 0..1);
/// then the arrows in it run toward him, and so does everything else.
#[allow(clippy::too_many_arguments)]
pub fn breath(b: &mut Bits, planet: &CurrentPlanet, dir: Vec3, way: Vec3, half: f32, (near, far): (f32, f32), t: f32, clock: f32, contrast: bool) {
    let on = Paper::at(planet, dir);
    let mid = on.z.dot(way).atan2(on.x.dot(way));
    let (hot, deep) = (b.danger * BRIGHT, b.danger * 1.05);
    let fan = (mid - half, mid + half);
    let full = t >= 1.0;
    on.slice(b, (near, far), fan, deep, if full { 0.17 } else { 0.12 });
    if !full {
        let edge = near + (far - near) * t;
        on.slice(b, (near, edge), fan, deep.lerp(hot, 0.35), 0.26);
        on.slice(b, ((edge - 0.10).max(near), edge), fan, hot.lerp(WHITE_HOT, 0.35), 0.9);
    }
    let (rim, ink, thick) = if pale(b, dir, contrast) { (hot, Vec3::ONE * 1.6, 0.16) } else { (hot, INK, 0.08) };
    for side in [-1.0f32, 1.0] {
        for (from, to, col, k) in [(-thick, 0.0, ink, 0.8), (0.0, 0.13, rim, 1.0)] {
            b.floor((0..=14).map(|i| {
                let r = near + (far - near) * i as f32 / 14.0;
                // (metres in from the edge, whatever that is in radians out there)
                let at = |m: f32| mid + side * (half - m / r);
                [(on.spot(at(from), r), col, k), (on.spot(at(to), r), col, k)]
            }));
        }
    }
    on.slice(b, (far, far + thick), fan, ink, 0.8);
    on.slice(b, (far - 0.13, far), fan, rim, 1.0);
    // the arrows: small ones, in three files that close up toward the mouth as everything does that
    // goes in there (one across the whole fan is a wall of red to whoever stands at the far end)
    if full {
        const N: usize = 4;
        let gap = (far - near) / N as f32;
        for (c, file) in [-0.60, 0.0, 0.60].into_iter().enumerate() {
            for k in 0..N {
                let r = far - (clock * 5.5 + (k as f32 + 0.36 * c as f32) * gap).rem_euclid(far - near);
                let fade = ((far - r) / 1.5).min((r - near) / 1.5).clamp(0.0, 1.0);
                let wide = 0.26 + 0.26 * r / far;
                for (grow, col, a) in [(0.065, INK, 0.7), (0.0, hot, 1.0)] {
                    let row = |side: f32| {
                        let (at, r) = (mid + file * half + side * (wide + grow) / r, r + side.abs() * wide * 0.8);
                        [(on.spot(at, r - grow), col, a * fade), (on.spot(at, r + 0.24 + grow), col, a * fade)]
                    };
                    b.floor([row(-1.0), row(0.0), row(1.0)]);
                }
            }
        }
    }
}

/// He has been sent for (`neighbours::herald`): a hoop round him, and the way he is about to come.
/// `t` runs from 0 to 1 when he sets off.
#[allow(clippy::too_many_arguments)]
pub fn sent_for(b: &mut Bits, planet: &CurrentPlanet, who: Vec3, big: f32, to: Vec3, t: f32, clock: f32, calm: bool, contrast: bool) {
    let taste = Taste { calm, contrast, clock };
    let long = sphere::arc_dist(who, to, planet.radius) - 1.2;
    let aim = (to - who * to.dot(who)).normalize_or_zero();
    let r = big * 0.75 + 0.5;
    target(b, &Paper::at(planet, who), r, 0.0, t, (1.0 - t) * 1.5, bite(t, 1.5, calm), &taste);
    if aim != Vec3::ZERO && long > r + 1.5 {
        lane(b, planet, who, aim, r + 0.3, long, t, false, (clock * 1.6).fract(), &taste);
    }
}

/// How far it is quiet round a librarian: a line of chalk with gaps in it, going round no faster
/// than somebody on tiptoe. It has no teeth: a silence does not hurt.
pub fn hush(b: &mut Bits, planet: &CurrentPlanet, dir: Vec3, r: f32, clock: f32, alpha: f32) {
    let on = Paper::at(planet, dir);
    const N: usize = 40;
    for i in 0..N {
        let a = (i as f32 + clock * 0.12) / N as f32 * TAU;
        on.slice(b, (r - 0.16, r), (a, a + 0.55 / N as f32 * TAU), Vec3::new(0.62, 0.74, 1.0) * 1.15, 0.62 * alpha);
    }
}

/// The way round somebody, `r` metres from him (`neighbours::wisp`). Whoever goes round draws it
/// behind himself, a third of the circle each: one of them is a line in the dust, two leave a way out,
/// and three are a cage. `them`: where on it each of them is, and how far along his aim (0: he takes
/// none); the arrow in front of him says so, and grows toward the man in the middle.
pub fn orbit(b: &mut Bits, planet: &CurrentPlanet, dir: Vec3, r: f32, them: &[(f32, f32)], alpha: f32) {
    if b.behind_the_world(dir, r) {
        return;
    }
    let on = Paper::at(planet, dir);
    let behind = |at: f32| them.iter().map(|t| (at - t.0).rem_euclid(TAU)).filter(|gap| *gap > 0.02).fold(TAU, f32::min);
    // (one after the other all the way round, a car's length more or less)
    let shut = them.len() > 2 && them.iter().all(|t| behind(t.0) < TAU / 3.0 + 0.45);
    let lit = pale(b, dir, false);
    let edge = if lit { None } else { Some((INK, 0.09, 0.45)) };
    // chalk hurts nobody: whatever does lies on top of it
    b.under(|b| {
        for (at, _) in them {
            let share = if shut { behind(*at) } else { behind(*at).min(TAU / 3.0) };
            for (col, grow, k) in edge.into_iter().chain([(Vec3::new(0.90, 1.0, 0.94) * 1.6, 0.0, 0.92)]) {
                // a point in front, as a comet has; and chalk runs out toward the end of a line, unless
                // the next one takes it up there
                b.floor((0..=26).map(|i| {
                    let f = (i as f32 - 2.0) / 24.0;
                    let (a, wide) = match i {
                        0 => (at + 0.10 + grow / r, 0.0),
                        1 => (at + 0.01, 0.34 + grow),
                        _ => (at - share * f, if shut { 0.11 } else { 0.13 - 0.11 * f } + grow),
                    };
                    [(on.spot(a, r - wide), col, k * alpha), (on.spot(a, r + wide), col, k * alpha)]
                }));
            }
        }
    });
    for (at, aim) in them.iter().filter(|(_, aim)| *aim > 0.0) {
        let (half, deep) = (0.30 + 0.40 * aim, 0.8 + 2.4 * aim);
        for (grow, col, k) in [(0.10, if lit { Vec3::ONE * 1.6 } else { INK }, 0.8), (0.0, b.danger * BRIGHT, 1.0)] {
            b.floor((0..=1).map(|i| {
                let (wide, near) = [(half + 1.6 * grow, r - 0.45 + grow), (0.0, r - 0.45 - deep - 3.0 * grow)][i];
                [-1.0, 1.0].map(|s| (on.spot(at + s * wide / r, near), col, k * alpha))
            }));
        }
    }
}

/// Everything in it goes round and in.
#[allow(clippy::too_many_arguments)]
pub(crate) fn whirl(b: &mut Bits, on: &Paper, r: f32, core: f32, arms: usize, turn: f32, col: Vec3, alpha: f32) {
    const N: usize = 22;
    for arm in 0..arms {
        let a0 = arm as f32 / arms as f32 * TAU - turn;
        b.floor((0..=N).map(|i| {
            let f = i as f32 / N as f32;
            let at = a0 - f * 3.4;
            let rr = core + (r - core) * (1.0 - f);
            let w = 0.5 * (0.05 + 0.13 * (1.0 - f)) * r * (f * 5.0).min(1.0);
            [(on.spot(at, rr - w), col, alpha), (on.spot(at, rr + w), col, alpha)]
        }));
    }
}

// ─── what a boss is about to do ─────────────────────────────────────────────

/// A place on a strip: metres along the great circle that leaves `from` toward `way`, and metres to
/// the side of it.
fn on_strip(planet: &CurrentPlanet, from: Vec3, way: Vec3, along: f32, side: f32) -> Vec3 {
    let across = way.cross(from).normalize_or(Vec3::X);
    let d = (sphere::offset_dir(from, way, along, planet.radius) + across * side / planet.radius).normalize();
    d * (planet.surface(d) + 0.11)
}

/// The same language for whatever shape it has (`bosses::Threat`), painted from the very thing that
/// hurts: `Arena::land` asks it who is in it, and this draws it.
pub(crate) fn threat(b: &mut Bits, planet: &CurrentPlanet, th: &Threat, taste: &Taste) {
    let here = th.left <= 0.0;
    let (t, left) = if here { (1.0, 1.0) } else { (th.told(), th.left) };
    let chatter = if here { 1.0 } else { bite(t, th.whole, taste.calm) };
    match th.shape {
        Shape::Disc { at, r, hole } => target(b, &Paper::at(planet, at), r, hole, t, left, chatter, taste),
        Shape::Stripe { from, way, start, long, half } => {
            strip(b, planet, (from, way), (start, long, half), t, left, chatter, th.dose == Dose::While, taste);
        }
        Shape::Wave { at, r, deep, .. } => wave(b, planet, at, r, deep, th.high, (t, here), taste),
        Shape::Outside { at, r } => {
            let on = Paper::at(planet, at);
            let (hot, col) = (b.danger * BRIGHT, b.danger * 1.05);
            let k = 0.35 + 0.65 * t;
            for (from, to, alpha) in [(0.0, 1.6, 0.40), (1.6, 3.6, 0.27), (3.6, 6.4, 0.15)] {
                on.hoop(b, r + from, r + to, col, alpha * k);
            }
            on.hoop(b, r - 0.09, r, if pale(b, on.up, taste.contrast) { Vec3::ONE * 1.6 } else { INK }, 0.8);
            on.hoop(b, r, r + 0.22, hot, k);
            let turn = if taste.calm { 0.0 } else { taste.clock * 0.05 };
            on.teeth(b, r + 0.15, -0.75 * chatter, (r * 3.4) as usize, turn, hot, k);
        }
        // (light is painted by whoever knows what is in its way: `bosses::paint`)
        Shape::Wedge { .. } | Shape::Light { .. } | Shape::Flood { .. } => {}
    }
}

/// A blow that comes down along a strip: it fills from its near end, and there are teeth down both
/// sides of it. If somebody is going to come down it himself, arrows go ahead of him.
#[allow(clippy::too_many_arguments)]
fn strip(b: &mut Bits, planet: &CurrentPlanet, (from, way): (Vec3, Vec3), (start, long, half): (f32, f32, f32), t: f32, left: f32, bite: f32, runs: bool, taste: &Taste) {
    let spot = |along: f32, side: f32| on_strip(planet, from, way, along, side);
    let (hot, deep) = (b.danger * BRIGHT, b.danger * 1.05);
    let last = if taste.calm { 0.0 } else { (1.0 - left / 0.13).clamp(0.0, 1.0) };
    let lay = |b: &mut Bits, (s0, s1): (f32, f32), (w0, w1): (f32, f32), col: Vec3, alpha: f32| {
        if s1 <= s0 + 0.01 {
            return;
        }
        let rows = ((s1 - s0) / 1.1).ceil().max(1.0) as usize;
        let cols = ((w1 - w0) / 1.8).ceil().max(1.0) as usize;
        for c in 0..cols {
            let (a, z) = (w0 + (w1 - w0) * c as f32 / cols as f32, w0 + (w1 - w0) * (c + 1) as f32 / cols as f32);
            b.floor((0..=rows).map(|i| {
                let s = s0 + (s1 - s0) * i as f32 / rows as f32;
                [(spot(s, a), col, alpha), (spot(s, z), col, alpha)]
            }));
        }
    };
    let edge = start + (long - start) * t;
    lay(b, (start, long), (-half, half), deep, 0.17);
    lay(b, (start, edge), (-half, half), deep.lerp(hot, 0.35).lerp(WHITE_HOT * 1.3, 0.6 * last), 0.42 + 0.45 * last);
    if t < 0.97 {
        lay(b, (edge - 0.12, edge), (-half, half), hot.lerp(WHITE_HOT, 0.35), 0.95);
    }
    let (rim, ink, thick) = if pale(b, from, taste.contrast) { (hot, Vec3::ONE * 1.6, 0.15) } else { (hot, INK, 0.075) };
    let line = 0.13;
    for s in [-1.0f32, 1.0] {
        let side = |b: &mut Bits, a: f32, z: f32, col: Vec3, alpha: f32| lay(b, (start, long), ((s * a).min(s * z), (s * a).max(s * z)), col, alpha);
        side(b, half, half + thick, ink, 0.80);
        side(b, half - line, half, rim, 1.0);
        let many = ((long - start) / 0.85).round().max(3.0) as usize;
        let step = (long - start) / many as f32;
        for i in 0..many {
            let at = start + (i as f32 + 0.5) * step;
            let tip = spot(at + step * 0.18, s * (half - line * 0.5 - 0.34 * bite));
            b.floor([[(spot(at - step * 0.33, s * (half - line * 0.5)), rim, 1.0), (spot(at + step * 0.33, s * (half - line * 0.5)), rim, 1.0)], [(tip, rim, 1.0), (tip, rim, 1.0)]]);
        }
    }
    for (a, z) in [(start, start + line), (long - line, long)] {
        lay(b, (a, z), (-half, half), rim, 1.0);
    }
    lay(b, (long, long + thick), (-half, half), ink, 0.80);
    if runs {
        let gap = 3.0;
        let march = if taste.calm { 0.5 } else { (taste.clock * (0.8 + 1.8 * t)).fract() };
        let wide = half * 0.55;
        for i in 0..((long - start) / gap) as usize {
            let at = start + (i as f32 + march) * gap + wide;
            if at > long - 0.3 {
                break;
            }
            let k = ((long - at) / 3.0).clamp(0.0, 1.0);
            for (grow, col, alpha) in [(0.08, INK, 0.75), (0.0, hot.lerp(WHITE_HOT, 0.25), 1.0)] {
                let row = |side: f32| {
                    let back = at - side.abs() * wide * 0.8;
                    [(spot(back - grow, side * (wide + grow)), col, k * alpha), (spot(back + 0.42 + grow, side * (wide + grow)), col, k * alpha)]
                };
                b.floor([row(-1.0), row(0.0), row(1.0)]);
            }
        }
    }
}

/// Something low that goes outward along the ground, to be jumped: a wall as high as it is, on a
/// band as deep as it is. While it only gathers, arrows say which way it will go.
#[allow(clippy::too_many_arguments)]
fn wave(b: &mut Bits, planet: &CurrentPlanet, at: Vec3, r: f32, deep: f32, high: f32, (t, here): (f32, bool), taste: &Taste) {
    let on = Paper::at(planet, at);
    let (hot, col) = (b.danger * BRIGHT, b.danger * 1.05);
    let half = planet.radius * std::f32::consts::PI * 0.5;
    if !here {
        on.hoop(b, 0.0, r * t, col, 0.40);
        on.hoop(b, r - 0.14, r, hot, 1.0);
        on.hoop(b, r, r + 0.08, INK, 0.8);
        for i in 0..12 {
            let a = i as f32 / 12.0 * TAU;
            let far = r + 0.5 + 2.6 * if taste.calm { 0.5 } else { (t * 2.6).fract() };
            for (grow, col, k) in [(0.07, INK, 0.75), (0.0, hot, 1.0)] {
                let row = |side: f32| {
                    let (w, back) = ((0.42 + grow) / far, 0.40 * side.abs());
                    [(on.spot(a + side * w, far - back - grow), col, k), (on.spot(a + side * w, far - back + 0.30 + grow), col, k)]
                };
                b.floor([row(-1.0), row(0.0), row(1.0)]);
            }
        }
        return;
    }
    if r > half {
        return;
    }
    // (it is spent before it has gone round the world)
    let k = ((half - r) / 6.0).clamp(0.0, 1.0);
    let (back, front) = ((r - deep * 0.5).max(0.0), r + deep * 0.5);
    on.hoop(b, (back - 1.6).max(0.0), back, col, 0.16 * k);
    on.hoop(b, back, front, col.lerp(hot, 0.5), 0.72 * k);
    on.hoop(b, front - 0.16, front, hot.lerp(WHITE_HOT, 0.4), k);
    on.hoop(b, front, front + 0.09, if pale(b, on.up, taste.contrast) { Vec3::ONE * 1.6 } else { INK }, 0.8 * k);
    on.teeth(b, front - 0.05, -0.55, ((r * 3.0) as usize).clamp(14, 90), 0.0, hot, k);
    // the wall of it
    let n = (18.0 + r * 5.0).min(110.0) as usize;
    let base: Vec<(Vec3, Vec3)> = (0..=n)
        .map(|i| {
            let p = on.spot(i as f32 / n as f32 * TAU, r + deep * 0.2);
            (p, p.normalize())
        })
        .collect();
    for (low, top, c0, c1, a0, a1) in [(0.0, 0.55, hot, hot, 0.75, 0.42), (0.55, 1.0, hot, hot.lerp(WHITE_HOT, 0.3), 0.42, 0.10)] {
        b.pane(base.iter().map(|(p, up)| [(*p + *up * high * low, c0, a0 * k), (*p + *up * high * top, c1, a1 * k)]));
    }
    b.pane(base.iter().map(|(p, up)| [(*p + *up * (high - 0.06), WHITE_HOT, 0.75 * k), (*p + *up * high, WHITE_HOT, 0.75 * k)]));
}

/// The hoops an elite wears, the pane a Warden holds up, and the shadow under a Meteoric that has
/// just left the ground.
#[allow(clippy::type_complexity)]
pub fn elites(
    time: Res<Time>,
    run: Option<Res<RunState>>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    q: Query<(&Enemy, &Affixes, Option<&AffixVis>, Has<Buried>, Option<&EnemyVis>)>,
) {
    let (Some(planet), Some(run)) = (planet, run) else { return };
    let (b, now) = (&mut *bits, time.elapsed_secs_wrapped());
    let sun = crate::daynight::Sun::of(&run);
    for (e, affixes, vis, buried, evis) in &q {
        if hidden(e, buried, evis) {
            continue;
        }
        let vis = vis.copied().unwrap_or_default();
        let on = Paper::at(&planet, e.dir);
        if vis.alt > 0.25 {
            let k = 0.55 + 0.6 * (1.0 - vis.alt / METEOR_APEX).clamp(0.0, 1.0);
            on.hoop(b, 0.0, e.scale * k, INK, 0.5);
        }
        for (slot, affix) in affixes.0.iter().enumerate() {
            let def = affix.def();
            let spin = if affix == Affix::Overclocked { 4.5 } else { 0.8 } * if slot % 2 == 0 { 1.0 } else { -1.0 };
            let mut r = e.scale * 0.8 + 0.55 + 0.34 * slot as f32;
            if affix == Affix::Nightborne {
                // it holds its breath until dark
                r *= if sun.is_night(e.dir) { 1.12 } else { 1.0 + 0.07 * (now * 7.0).sin() };
            }
            let (n, col) = (def.ring_segments.max(1), lin(def.aura) * 1.6);
            let share = TAU / n as f32;
            let span = if n == 1 { TAU } else { share * 0.66 };
            for i in 0..n {
                let a = now * spin + slot as f32 + i as f32 * share;
                let pad = if n == 1 { 0.0 } else { 0.05 / r };
                on.slice(b, (r - 0.05, r + 0.23), (a - pad, a + span + pad), INK, 0.80);
                on.slice(b, (r, r + 0.18), (a, a + span), col, 1.0);
                if affix == Affix::CursedTouched {
                    // a crown
                    let (m, half) = (a + span * 0.5, span * 0.28);
                    for (grow, c, k) in [(0.06, INK, 0.80), (0.0, col, 1.0)] {
                        let tip = on.spot(m, r + 0.52 + grow);
                        b.floor([[(on.spot(m - half - grow / r, r + 0.14), c, k), (on.spot(m + half + grow / r, r + 0.14), c, k)], [(tip, c, k), (tip, c, k)]]);
                    }
                }
            }
        }
        if affixes.0.has(Affix::Warden) && vis.shield > 0.02 {
            pane(b, &planet, e, &vis, now);
        }
    }
}

/// A Warden's shield: a pane of glass, bent round it on the side it is facing, lower for every
/// blow it has taken.
fn pane(b: &mut Bits, planet: &CurrentPlanet, e: &Enemy, vis: &AffixVis, now: f32) {
    let up = e.dir;
    let ahead = (vis.heading - up * vis.heading.dot(up)).normalize_or(sphere::tangent_frame(up).0);
    let side = ahead.cross(up);
    let foot = planet.surface_point(up) + up * (0.05 + vis.alt);
    let r = e.scale * 0.85 + 0.45;
    let high = e.scale * (0.55 + 0.6 * vis.shield.clamp(0.0, 1.0));
    let col = lin(Affix::Warden.def().aura) * 1.6;
    // (it leans out toward the top)
    let spot = |a: f32, h: f32| foot + (ahead * a.cos() + side * a.sin()) * r * (1.0 + 0.10 * h) + up * high * h;
    let mut sheet = |(a, c): (f32, f32), (low, top): (f32, f32), lean: f32, col: Vec3, alpha: f32| {
        const N: usize = 14;
        b.pane((0..=N).map(|i| {
            let at = a + (c - a) * i as f32 / N as f32;
            [(spot(at, low), col, alpha), (spot((at + lean).clamp(-WARDEN_SHIELD_HALF, WARDEN_SHIELD_HALF), top), col, alpha)]
        }));
    };
    let half = WARDEN_SHIELD_HALF;
    sheet((-half, half), (0.0, 1.0), 0.0, col, 0.09);
    // a light goes across it now and then, as it does on glass
    let gleam = (now * 0.45).fract() * 2.6 * half - 1.3 * half;
    for (from, to, alpha) in [(0.0, 0.22, 0.30), (0.30, 0.38, 0.24)] {
        let (a, c) = ((gleam + from).clamp(-half, half), (gleam + to).clamp(-half, half));
        if c > a {
            sheet((a, c), (0.03, 0.97), 0.30, WHITE_HOT, alpha);
        }
    }
    for (low, top) in [(0.0, 0.05), (0.95, 1.0)] {
        sheet((-half, half), (low, top), 0.0, col, 0.95);
    }
    for s in [-1.0f32, 1.0] {
        let edge = half * s;
        sheet((edge.min(edge - 0.07 * s), edge.max(edge - 0.07 * s)), (0.0, 1.0), 0.0, col, 0.95);
    }
}

/// What is his, or his friends': the hoop of a slam going out, the light where somebody has
/// blinked, the fire he leaves behind him, and the hole that everybody else is falling into.
#[allow(clippy::too_many_arguments)]
pub fn friendly(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    mut bits: ResMut<Bits>,
    waves: Query<&SlamWave>,
    flares: Query<&BlinkFlare>,
    fires: Query<&TrailPatch>,
    men: Query<&Transform>,
    holes: Query<&Singularity>,
) {
    let Some(planet) = planet else { return };
    let (t, dt) = (time.elapsed_secs_wrapped(), time.delta_secs());
    // (all of it under the warnings, whoever paints first)
    bits.under(|b| {
        let mut rng = rand::thread_rng();
        for w in &waves {
            let on = Paper::at(&planet, w.dir);
            let k = (w.age / SLAM_RING_SECS).clamp(0.0, 1.0);
            let r = w.radius * (1.0 - (1.0 - k).powi(3)); // fast out, settling
            let col = if w.dud { Vec3::splat(0.55) } else { Vec3::new(1.0, 0.80, 0.30) * BRIGHT };
            let wide = (0.30 * w.radius * (1.0 - k)).max(0.02);
            on.hoop(b, (r - wide).max(0.0), r, col, 0.85 * (1.0 - k * k));
            on.hoop(b, r, r + 0.09, WHITE_HOT, 0.9 * (1.0 - k));
        }
        for f in &flares {
            let k = (f.age / BLINK_FLARE_SECS).clamp(0.0, 1.0);
            b.shaft(planet.surface_point(f.dir), BLINK_FLARE_HEIGHT, 2.2 * (1.0 - k), Vec3::new(0.5, 0.95, 1.0) * BRIGHT, 1.0 - 0.4 * k);
        }
        // each man's fire in the order he laid it, in as many pieces as he has stood still between
        let mut fires: Vec<&TrailPatch> = fires.iter().collect();
        fires.sort_by(|a, b| a.owner_pid.cmp(&b.owner_pid).then(a.laid.total_cmp(&b.laid)));
        let goes_on = |a: &&TrailPatch, b: &&TrailPatch| a.owner_pid == b.owner_pid && b.laid - a.laid < 3.0 * COMET_TAIL_DROP_SECS && sphere::arc_dist(a.dir, b.dir, planet.radius) < WAKE_GAP;
        for tail in fires.chunk_by(goes_on) {
            let last = tail[tail.len() - 1];
            let heels = men
                .get(last.owner)
                .map(|tf| tf.translation.normalize_or(last.dir))
                .ok()
                .filter(|d| last.life > COMET_TAIL_LIFE - 1.5 * COMET_TAIL_DROP_SECS && sphere::arc_dist(*d, last.dir, planet.radius) < WAKE_GAP);
            wake(b, &planet, tail, heels, t, dt, &mut rng);
        }
        let col = lin(Color::srgb(0.7, 0.4, 1.0));
        for h in &holes {
            let on = Paper::at(&planet, h.dir);
            let k = (h.life / 0.3).min(1.0) * ((h.max - h.life) / 0.3).min(1.0);
            whirl(b, &on, h.radius * k, 0.7 * k, 4, t * 3.4, col * 1.5, 0.55);
            whirl(b, &on, h.radius * 0.8 * k, 0.5 * k, 4, t * 3.4 + 0.5, col * 0.5, 0.45);
            on.hoop(b, h.radius * k - 0.10, h.radius * k, col * BRIGHT, 0.75);
            on.hoop(b, 0.0, 1.1 * k, INK, 0.9);
        }
    });
}

/// Further apart than this, m, two patches of fire are two fires (he blinked, or was thrown).
const WAKE_GAP: f32 = 6.0;

/// The fire he leaves behind him, oldest first: two ragged lines that start at his heels and part
/// like a wake, to as wide as it burns, with scorched ground between them. They cool as they age
/// and break up, and over its last second the whole of it goes out from the edge inward.
///
/// Amber, not red (danger is red), with no teeth, and nowhere a closed shape: a ring on the ground
/// is where something is about to land, and sixteen of them in a row was all anybody could see.
fn wake(b: &mut Bits, planet: &CurrentPlanet, tail: &[&TrailPatch], heels: Option<Vec3>, t: f32, dt: f32, rng: &mut impl Rng) {
    const STEPS: usize = 4;
    let (ash, ember, flame) = (Vec3::new(0.05, 0.03, 0.03), Vec3::new(1.0, 0.33, 0.03) * 2.3, Vec3::new(1.0, 0.74, 0.20) * 3.0);
    // (where, how long it has left, when it was laid, whether it has gone up)
    let mut way: Vec<(Vec3, f32, f32, f32)> = tail.iter().map(|f| (f.dir, f.life, f.laid, f32::from(f.ignited))).collect();
    let newest = way[way.len() - 1];
    match heels {
        Some(d) => way.push((d, COMET_TAIL_LIFE, newest.2 + COMET_TAIL_LIFE - newest.1, 0.0)),
        // (one patch by itself still burns: a short stroke of it)
        None if way.len() == 1 => way.push((sphere::offset_dir(newest.0, sphere::tangent_frame(newest.0).0, 1.2, planet.radius), newest.1, newest.2 + 0.1, newest.3)),
        None => {}
    }
    let n = way.len();
    let spot = |d: Vec3, side: Vec3, out: f32| {
        let d = sphere::offset_dir(d, side, out, planet.radius);
        d * (planet.surface(d) + 0.10)
    };
    // (middle, to the right, half width, how old 0..1, gone up, where the pattern is)
    let rows: Vec<(Vec3, Vec3, f32, f32, f32, f32)> = (0..=(n - 1) * STEPS)
        .map(|k| {
            let (i, f) = ((k / STEPS).min(n - 2), (k - (k / STEPS).min(n - 2) * STEPS) as f32 / STEPS as f32);
            let at = |j: isize| way[(i as isize + j).clamp(0, n as isize - 1) as usize];
            let (p, q, r, s) = (at(-1).0, at(0).0, at(1).0, at(2).0);
            // a curve through where he has been, and which way he was going
            let (c1, c2, c3) = (r - p, 2.0 * p - 5.0 * q + 4.0 * r - s, 3.0 * q - p - 3.0 * r + s);
            let dir = (q + 0.5 * f * (c1 + f * (c2 + f * c3))).normalize_or(q);
            let along = (c1 + f * (2.0 * c2 + 3.0 * f * c3)).normalize_or(r - q);
            let mix = |a: f32, b: f32| a + (b - a) * f;
            let (life, laid, up) = (mix(at(0).1, at(1).1), mix(at(0).2, at(1).2), mix(at(0).3, at(1).3));
            // narrow at his heels, or closed where there are none; and closed at the far end
            let since = COMET_TAIL_LIFE - life;
            let head = if heels.is_some() { 0.26 + 0.74 * (since / 0.30).clamp(0.0, 1.0).sqrt() } else { ((n - 1) as f32 - i as f32 - f).clamp(0.0, 1.0).sqrt() };
            let foot = (i as f32 + f).min(1.0).sqrt();
            let wide = COMET_TAIL_RADIUS * (1.0 + 0.35 * up) * life.clamp(0.0, 1.0) * head * foot;
            (dir, along.cross(dir).normalize_or_zero(), wide, since / COMET_TAIL_LIFE, up, laid)
        })
        .collect();
    let ragged = |laid: f32, s: f32| 0.85 + 0.09 * (laid * 11.0 + s * 1.7).sin() + 0.08 * (laid * 29.0 - s * 2.3 + t * 5.0).sin();
    for half in [-1.0f32, 1.0] {
        b.floor(rows.iter().map(|&(d, side, w, old, _, laid)| {
            let alpha = 0.46 * (1.0 - 0.45 * old);
            [(spot(d, side, 0.0), ash, alpha), (spot(d, side, half * w * ragged(laid, half)), ash, alpha)]
        }));
        // the line: flame at his heels, embers behind, and then only here and there
        let mut line = |from: f32, to: f32, hot: Vec3, cold: Vec3, ends: f32| {
            b.floor(rows.iter().map(|&(d, side, w, old, up, laid)| {
                let edge = w * ragged(laid, half);
                let lasts = 0.5 + 0.28 * (laid * 19.0 + half).sin() + 0.22 * (laid * 43.0 - half * 2.0).sin();
                let alpha = (((lasts - (old * 1.5 - 0.45)) * 5.0).clamp(0.0, 1.0) * (1.0 - old / ends)).max(up * 0.9).clamp(0.0, 0.95);
                let col = hot.lerp(cold, (old * 2.2 * (1.0 - up)).min(1.0));
                let thick = (0.24 + 0.08 * (laid * 37.0 + half * 2.0 - t * 7.0).sin()) * (1.0 - 0.45 * old);
                [(spot(d, side, half * (edge - thick * from).max(0.0)), col, alpha), (spot(d, side, half * (edge - thick * to).max(0.0)), col, alpha)]
            }))
        };
        line(1.0, 0.0, ember, ember * 0.55, 1.15);
        line(0.72, 0.30, flame, ember, 0.55);
    }
    // flames standing on it, most of them, and the tallest, where he has just been
    for &(d, side, w, old, up, laid) in &rows {
        let fresh = ((1.0 - old) * (1.0 - old)).max(up);
        let many = (fresh * 17.0 + 1.2) / STEPS as f32 * dt;
        if w > 0.3 && rng.gen::<f32>() < many {
            let s = if rng.gen::<bool>() { 1.0 } else { -1.0 };
            let at = spot(d, side, s * w * ragged(laid, s) - s * 0.12);
            b.lick(at, d, rng.gen_range(0.32..0.62) + 0.42 * fresh, rng.gen_range(0.34..0.58), flame, ember);
        }
    }
}

/// A good place to stand: a clean hoop, and round the edge of it how far along things are.
pub fn place_to_stand(b: &mut Bits, planet: &CurrentPlanet, dir: Vec3, r: f32, done: f32, col: Vec3, ready: Vec3) {
    let on = Paper::at(planet, dir);
    on.hoop(b, 0.0, r, col, 0.10 + 0.12 * done);
    on.hoop(b, r, r + 0.075, INK, 0.75);
    on.hoop(b, r - 0.16, r, col * BRIGHT, 0.95);
    if done > 0.005 {
        on.slice(b, (r - 0.62, r - 0.24), (0.0, TAU * done.min(1.0)), ready * BRIGHT, 0.95);
    }
}

/// Rules-check: whatever is painted lies ON the ground of every world, and what is painted as
/// dangerous is exactly what hurts: a rim at the blow's true radius from the first frame to the
/// last, and teeth on it, whatever the viewer has asked for.
pub fn self_check() -> Result<(), String> {
    use crate::content::planets::PlanetKind;
    for kind in PlanetKind::ALL {
        let radius = kind.def().radius;
        let planet = CurrentPlanet { kind, radius, terrain: crate::relief::Terrain::new(kind, radius, 5) };
        for (n, dir) in sphere::fib_sphere(40).into_iter().enumerate() {
            for (r, hole) in [(3.2, 0.0), (7.0, 7.0 * SLAM_SAFE_FRACTION)] {
                for contrast in [false, true] {
                    let mut b = Bits::default();
                    b.danger = Vec3::X;
                    let t = n as f32 / 39.0;
                    target(&mut b, &Paper::at(&planet, dir), r, hole, t, 1.0 - t, bite(t, 1.4, n % 2 == 0), &Taste { calm: n % 2 == 0, contrast, clock: n as f32 });
                    let (mut rim, mut far, mut low) = (0, 0.0f32, f32::MAX);
                    for (p, _, _) in b.painted() {
                        let d = p.normalize_or(Vec3::Y);
                        low = low.min(p.length() - planet.surface(d));
                        let out = sphere::arc_dist(d, dir, radius);
                        far = far.max(out);
                        rim += ((out - r).abs() < 0.02) as usize;
                    }
                    if low < 0.05 {
                        return Err(format!("{kind:?}: a warning lies {low:.2} m over the ground it is painted on"));
                    }
                    // between its corners the crust may come up through it, but never so far that
                    // the picture would take that for a hill in front of it
                    let through = b
                        .painted_faces()
                        .flat_map(|[p, q, s]| [(p + q) * 0.5, (q + s) * 0.5, (s + p) * 0.5, (p + q + s) / 3.0])
                        .map(|p| planet.surface(p.normalize_or(Vec3::Y)) - p.length())
                        .fold(0.0, f32::max);
                    if through > PAINT_RISES - 0.1 {
                        return Err(format!("{kind:?}: {through:.2} m of ground stands up through a warning {r} m wide"));
                    }
                    if rim < 60 || !(r..r + 0.2).contains(&far) {
                        return Err(format!("{kind:?}: a blow {r} m wide is drawn {far:.2} m wide ({rim} corners on its edge)"));
                    }
                }
            }
        }
    }
    // chatter: never more than three a second for somebody who has asked for calm
    let peaks = |calm: bool| {
        let f: Vec<f32> = (0..=2000).map(|i| bite(i as f32 / 2000.0, 1.0, calm)).collect();
        f.windows(3).filter(|w| w[1] > w[0] && w[1] >= w[2]).count()
    };
    if peaks(true) > 3 || peaks(false) <= peaks(true) {
        return Err(format!("the teeth chatter {} times a second, {} for somebody who has asked for calm", peaks(false), peaks(true)));
    }
    Ok(())
}
