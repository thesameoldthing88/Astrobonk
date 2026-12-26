//! THE CRATERPILLAR, the Moon's: a string of helmets, every one of them off somebody's head, that
//! has been going round looking for them.
//!
//! 1. *The chase.* A train that does not stop. Its body is a wall, and a wall can be jumped: it
//!    comes at you down a lane, and it lays itself round you and pulls tight.
//! 2. *The bloom.* It goes under; the ground splits in a star round where you stand; it comes up
//!    through the middle and dives in again, three times, faster every time. The third time it gets
//!    stuck, with its back out of the ground, and that is soft.
//! 3. *The choir.* It comes apart. Twelve helmets hop after you, each on its own beat and each
//!    singing its own note when it lands, so that between them it is the lullaby, with a hole in
//!    it for every one you bonk. The last one left is the head. It cries, a little.

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::Craterpillar;
use crate::horde::HordeMat;
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

pub const PHASES: [Phase; 3] = [
    Phase {
        name: "",
        until: 0.62,
        enter: 3.4,
        moves: &[m(Does::Train, 0.0, 4.0, 0.0), m(Does::Charge, 1.05, 1.7, 0.7), m(Does::Train, 0.0, 2.4, 0.0), m(Does::Coil, 0.9, 3.4, 1.2)],
        round: 4,
    },
    Phase {
        name: "THE BLOOM",
        until: 0.29,
        enter: 1.8,
        moves: &[m(Does::Bloom, 1.75, 2.7, 0.0), m(Does::Bloom, 1.35, 2.5, 0.0), m(Does::Bloom, 1.0, 1.55, 0.0), m(Does::Stuck, 0.0, 4.8, 1.1)],
        round: 4,
    },
    Phase {
        name: "THE CHOIR",
        until: 0.0,
        enter: 2.6,
        moves: &[m(Does::Choir, 0.0, FOREVER, 0.0), m(Does::Alone, 0.0, FOREVER, 0.0)],
        round: 1,
    },
];

/// How many helmets hang behind the head, and how big each is against it: a body that can be
/// jumped (`run_jump` clears about two and a half metres), more easily the nearer to its tail.
pub const WORM_SEGMENTS: usize = 12;
pub fn girth(i: usize) -> f32 {
    [0.66, 0.60, 0.565, 0.535, 0.51, 0.49, 0.47, 0.455, 0.44, 0.425, 0.41, 0.385][i.min(WORM_SEGMENTS - 1)] * Craterpillar.def().scale
}

/// Metres between two recorded places, and how many are kept: all of its length, and a bit.
const TRAIL_STEP: f32 = 0.4;
const TRAIL: usize = 96;

/// Where the head has been: the ground under it, and how far over that (or under) its feet were.
/// The body goes where the head went.
#[derive(Component, Default)]
pub struct CraterpillarHead {
    pub trail: VecDeque<(Vec3, f32)>,
}

/// One bead, following the head's trail.
#[derive(Component)]
pub struct CraterpillarSegment {
    pub head: Entity,
    pub idx: usize,
    pub scale: f32,
}

// how it comes: the ground swells; on the stroke it is out of it, straight up, a tower of helmets; it
// has a look round from up there; and it lets itself fall, toward whoever it is.
pub const STROKE: f32 = 1.56;
/// How high it stands, and how far on it comes down; when it lets go, and when it has landed.
const TOWER: (f32, f32) = (5.2, 5.5);
pub(super) const TOPPLES: (f32, f32) = (2.62, 3.04);

/// Has it come down, within these last `dt` seconds, off the tower it was?
pub fn toppled(f: &Fight, dt: f32) -> bool {
    f.phase == 0 && f.step == Step::Enter && f.t >= TOPPLES.1 && f.t - dt < TOPPLES.1
}

/// How high it is going to stand, or stands: for whoever wants to have it in the picture.
pub fn stands(f: &Fight) -> f32 {
    TOWER.0 * (1.0 - ((f.t - TOPPLES.0) / (TOPPLES.1 - TOPPLES.0)).clamp(0.0, 1.0))
}

/// How far the ground is up over it that is about to break.
pub fn swell(f: &Fight) -> Option<f32> {
    coming(Craterpillar, f).then(|| (f.t / STROKE).powf(1.6))
}

// how it goes
const TRAIN: (f32, f32) = (6.6, 0.95);
const CHARGE: (f32, f32) = (15.5, 27.0);
const CHARGE_HALF: f32 = 2.3;
/// It has made up its mind where to by this much of the warning.
const LOCKS: f32 = 0.68;
/// The ring it lays: how wide it begins, how wide it is when it bites, how fast it runs round.
const COIL: (f32, f32, f32) = (8.6, 4.3, 15.0);
/// The bloom: how wide it comes up, how far on it goes in again, how high it goes over, and how
/// long that takes.
const BLOOM_R: f32 = 4.7;
const ARCH: (f32, f32, f32) = (13.5, 6.6, 1.5);
/// How deep it goes.
const DEEP: f32 = 7.0;
/// Of the last third: how much the choir carries between them, and the head on its own.
pub const ALONE: f32 = 0.10;
/// The choir: a bar of twelve notes, one for every helmet, sung as it comes down. Half the bar it
/// is in the air, and half of it it sits there.
pub const NOTE_SECS: f32 = 0.24;
pub const BAR_SECS: f32 = NOTE_SECS * WORM_SEGMENTS as f32;
pub const HOP_SECS: f32 = BAR_SECS * 0.5;
/// How far one can hop, and how high over the longest of them.
const HOP: (f32, f32) = (10.5, 2.9);
/// Off the string they are only helmets: so much of the size they had on it.
const SOLO: f32 = 0.66;
/// They sit in the round, this far from whoever they sing to (with the lens inside the ring, and
/// nobody between it and him), and take turns: on every bar one in so many comes for him. When
/// there are only so many left, they all do.
const STALLS: f32 = 9.2;
const TURNS: (usize, usize) = (3, 4);
/// How long one of them is in the air as it pops out of the ground.
const CORK_SECS: f32 = 0.75;
const HOP_R: f32 = 1.55;

/// The body, when it is raised: every bead of it is somebody a shot can land on.
pub(super) fn string(commands: &mut Commands, assets: &EnemyAssets, head: Entity, dir: Vec3, pos: Vec3) {
    commands.entity(head).insert(CraterpillarHead::default());
    for i in 0..WORM_SEGMENTS {
        let scale = girth(i);
        commands.spawn((
            Enemy { kind: EnemyKind::Bruiser, scale: scale * 0.86, xp: 3.0, elite: false, ..body_of(Craterpillar, dir) },
            Part { boss: head, idx: i as u8, role: Role::Body, from: dir, to: dir, t: 0.0, whole: 1.0, high: -DEEP },
            (CraterpillarSegment { head, idx: i, scale }, crate::met::Whose(crate::met::Who::Boss(Craterpillar))),
            Buried { timer: f32::INFINITY },
            crate::bestiary::SelfSteered,
            horde::body(assets.bead_meshes[i].clone(), assets.horde_mat.clone()),
            Transform::from_translation(pos - dir * DEEP).with_scale(Vec3::splat(scale)),
            StageScoped,
        ));
    }
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) => {
            me.f.mark = here;
            match me.f.phase {
                1 => w.reinforce(here, 9),
                2 => come_apart(me, w),
                _ => {}
            }
        }
        (Step::Warn, Does::Coil) => {
            if let Some(s) = w.nearest(here) {
                me.f.aim = w.ahead(&s, 0.3);
            }
        }
        (Step::Strike, Does::Coil) => {
            let out = toward(me.f.aim, here).unwrap_or(-me.f.way);
            let (x, z) = sphere::tangent_frame(me.f.aim);
            me.f.extra = out.dot(z).atan2(out.dot(x));
            // round the way it is already going (`mark` says which: the pole it turns about)
            me.f.mark = if me.f.aim.cross(out).dot(me.f.way) < 0.0 { -me.f.aim } else { me.f.aim };
        }
        (Step::Warn, Does::Bloom) => {
            me.f.mark = here;
            if let Some(s) = w.nearest(here) {
                me.f.aim = w.ahead(&s, 0.35);
            }
            me.f.way = toward(me.f.aim, here).map_or(flat(me.f.way, me.f.aim), |back| -back);
        }
        (Step::Warn, Does::Alone) => me.f.mark = here,
        _ => {}
    }
}

/// Every bead a man of his own, and all the health that is left but the head's shared out among
/// them.
fn come_apart(me: &mut Me, w: &mut Arena) {
    let share = me.e.max_hp * (PHASES[1].until - ALONE) / WORM_SEGMENTS as f32;
    let (here, radius) = (me.e.dir, w.planet.radius);
    let (x, z) = sphere::tangent_frame(here);
    for (id, mut e, mut p) in &mut w.parts {
        if p.boss != me.id || p.role != Role::Body {
            continue;
        }
        p.role = Role::Choir;
        (e.hp, e.max_hp, e.damage, e.speed, e.xp) = (share, share, 0.0, 0.0, 6.0);
        let a = p.idx as f32 / WORM_SEGMENTS as f32 * TAU;
        (p.from, p.to) = (here, sphere::offset_dir(here, x * a.cos() + z * a.sin(), 7.5 + (p.idx % 3) as f32 * 1.6, radius));
        // out of the ground one after another, like corks
        (p.t, p.whole) = (-0.7 - 0.10 * p.idx as f32, CORK_SECS);
        e.dir = here;
        w.commands.entity(id).try_insert(Buried { timer: f32::INFINITY });
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    let does = me.f.does(me.kind);
    let quarry = w.nearest(me.e.dir);
    let radius = w.planet.radius;
    if me.f.phase == 2 && me.f.step == Step::Enter {
        sing(me, w, false);
    }
    match (me.f.step, does) {
        (Step::Enter, _) if me.f.phase == 0 => {
            // whoever of the horde stood on top of it goes up with the ground
            let (hole, dent) = (Shape::Disc { at: me.f.mark, r: 5.5, hole: 0.0 }, Shape::Disc { at: me.e.dir, r: 3.6, hole: 0.0 });
            if just_there(me.kind, me.f, me.dt) {
                w.land((me.id, me.kind), 0.0, &Threat::once(hole, 0.0, 1.0).throws(9.0, 7.0), 0.0, me.dt);
            } else if toppled(me.f, me.dt) {
                w.land((me.id, me.kind), 0.0, &Threat::once(dent, 0.0, 1.0).throws(6.0, 8.0), 0.0, me.dt);
            }
        }
        (Step::Enter, _) => {}
        (_, Does::Train) => {
            // past whoever steps aside, and round again: it is a train
            if let Some(s) = quarry.filter(|s| w.arc(me.e.dir, s.dir) > 5.0) {
                me.turn(me.toward(s.dir), TRAIN.1);
            }
            me.go(&w.planet, TRAIN.0);
        }
        (Step::Warn, Does::Charge) => {
            if let Some(s) = quarry.filter(|_| me.through() < LOCKS) {
                me.turn(me.toward(w.ahead(&s, 0.25)), 3.0);
            }
            me.go(&w.planet, 1.6);
        }
        (Step::Strike, Does::Charge) => me.go(&w.planet, CHARGE.0),
        (Step::Rest, Does::Charge) => me.go(&w.planet, CHARGE.0 * (1.0 - me.through()).max(0.42)),
        (Step::Warn, Does::Coil) => {
            // to the edge of the ring it is going to lay, on the slant
            let out = toward(me.f.aim, me.e.dir).unwrap_or(me.f.way);
            let side = me.f.aim.cross(out);
            let side = if side.dot(me.f.way) < 0.0 { -side } else { side };
            let gate = sphere::offset_dir(me.f.aim, (out + side * 0.8).normalize(), COIL.0, radius);
            me.turn(me.toward(gate), 4.5);
            me.go(&w.planet, 12.0);
        }
        (Step::Strike, Does::Coil) => {
            let side = if me.f.mark.dot(me.f.aim) < 0.0 { -1.0 } else { 1.0 };
            let now = w.arc(me.e.dir, me.f.aim);
            let want = COIL.0 + (COIL.1 + 0.6 - COIL.0) * (me.through() * 1.15).min(1.0).powf(0.8);
            let r = now + (want - now) * (1.0 - (-5.0 * me.dt).exp());
            me.f.extra += side * COIL.2 * me.dt / r.max(2.0);
            let (x, z) = sphere::tangent_frame(me.f.aim);
            let at = sphere::offset_dir(me.f.aim, x * me.f.extra.cos() + z * me.f.extra.sin(), r, radius);
            me.f.way = flat(toward(me.e.dir, at).unwrap_or(me.f.way), at);
            me.e.dir = at;
        }
        (Step::Rest, Does::Coil) => me.go(&w.planet, 9.0),
        (Step::Warn, Does::Bloom) => {
            // under your feet for as long as it is still looking; then it has made up its mind
            if let Some(s) = quarry.filter(|_| me.through() < 0.5) {
                let far = w.arc(me.f.aim, s.dir);
                me.f.aim = sphere::step_toward(me.f.aim, s.dir, far.min(11.0 * me.dt) / radius);
                me.f.way = toward(me.f.aim, me.f.mark).map_or(flat(me.f.way, me.f.aim), |back| -back);
            }
        }
        (_, Does::Choir) => {
            let (many, health) = sing(me, w, true);
            me.e.hp = me.e.max_hp * ALONE + health;
            if many == 0 {
                me.f.call(1);
            } else if let Some(s) = quarry {
                // It keeps its distance, and beats time. (And it goes where its choir goes: whoever
                // leads them half round the world has it behind him when the last of them is gone.)
                let far = w.arc(me.e.dir, s.dir);
                if far < 11.0 {
                    me.turn(-me.toward(s.dir), 2.4);
                    me.go(&w.planet, 4.4);
                } else {
                    me.turn(me.toward(s.dir), 2.4);
                    me.go(&w.planet, 10.0 * ((far - 14.0) / 3.0).clamp(0.0, 1.0));
                }
            }
        }
        (_, Does::Alone) => {
            // Nobody left to follow it. It runs, not very fast; and when it has got away it stops,
            // because it would like to know whether anybody is coming
            if let Some(s) = quarry {
                let far = w.arc(me.e.dir, s.dir);
                let runs = ((14.0 - far) / 3.0).clamp(0.0, 1.0);
                let away = -me.toward(s.dir);
                if runs > 0.0 {
                    me.turn(Quat::from_axis_angle(me.e.dir, (me.f.clock * 1.7).sin() * 0.9) * away, 3.0);
                } else {
                    me.turn(-away, 2.0);
                }
                me.go(&w.planet, 4.6 * runs);
            }
        }
        _ => {}
    }
}

/// The host's choir: every helmet hops on its own beat of the bar, to a place in the round or, if
/// it is his turn, on top of somebody. How many are left, and how much health between them.
fn sing(me: &Me, w: &mut Arena, hunting: bool) -> (usize, f32) {
    let (souls, radius, dt) = (w.souls.clone(), w.planet.radius, me.dt);
    let mut rng = rand::thread_rng();
    let (mut many, mut health) = (0, 0.0);
    let taken: Vec<Vec3> = w.parts.iter().filter(|(.., p)| p.boss == me.id).map(|(.., p)| p.to).collect();
    let singers = w.parts.iter().filter(|(_, e, p)| p.boss == me.id && p.role == Role::Choir && e.hp > 0.0).count();
    let bar = (me.f.t / BAR_SECS) as usize;
    let mut down: Vec<Threat> = Vec::new();
    for (_, mut e, mut p) in &mut w.parts {
        if p.boss != me.id || p.role != Role::Choir || e.hp <= 0.0 {
            continue;
        }
        many += 1;
        health += e.hp;
        crate::enemies::tick_enemy(&mut e, dt);
        p.t += dt;
        if p.t < p.whole {
            continue;
        }
        let over = p.t - p.whole;
        if p.from != p.to || !hunting {
            // down: he sings, and stays where he is for half a bar
            if let Some(th) = landing(&p).filter(|_| hunting) {
                down.push(Threat { left: 0.0, ..th });
            }
            (p.from, p.t, p.whole) = (p.to, over, if p.whole == HOP_SECS { BAR_SECS - HOP_SECS } else { CORK_SECS });
            continue;
        }
        // (they sing in turn, and each comes down on his own beat of the bar. The first time he
        // has to find it)
        if p.whole == CORK_SECS {
            p.t = 0.0;
            p.whole = (p.idx as f32 * NOTE_SECS - HOP_SECS - me.f.t).rem_euclid(BAR_SECS).max(0.01);
            continue;
        }
        (p.t, p.whole) = (over, HOP_SECS);
        let Some(s) = souls.iter().max_by(|a, b| a.dir.dot(p.from).total_cmp(&b.dir.dot(p.from))) else { continue };
        let far = sphere::arc_dist(p.from, s.dir, radius);
        let solo = singers <= TURNS.1 || (bar + p.idx as usize) % TURNS.0 == 0;
        let mut to = p.from;
        for go in 0..8 {
            to = if solo {
                // not all of them on one spot: whoever comes later goes beside it
                let way = toward(p.from, s.dir).unwrap_or_else(|| sphere::tangent_frame(p.from).0);
                let slant = Quat::from_axis_angle(p.from, rng.gen_range(-0.06..0.06) * (1 + go) as f32) * way;
                sphere::offset_dir(p.from, slant, far.min(HOP.0) * rng.gen_range(0.92..1.04), radius)
            } else {
                // back to the round, the short way, and there on to the next seat
                let out = toward(s.dir, p.from).unwrap_or_else(|| sphere::tangent_frame(s.dir).0);
                let slant = Quat::from_axis_angle(s.dir, rng.gen_range(-0.22..0.22) * (2 + go) as f32) * out;
                let seat = sphere::offset_dir(s.dir, slant, STALLS * rng.gen_range(0.94..1.16), radius);
                let off = sphere::arc_dist(p.from, seat, radius);
                sphere::step_toward(p.from, seat, off.min(HOP.0) / radius)
            };
            if taken.iter().all(|t| sphere::arc_dist(*t, to, radius) > if solo { 2.0 } else { 2.9 }) {
                break;
            }
        }
        p.to = to;
    }
    for th in down {
        w.land((me.id, me.kind), me.e.damage, &th, 0.0, dt);
    }
    (many, health)
}

/// Where its feet are while it is in the air, or under the ground: the same on every machine.
pub(super) fn track(f: &Fight, planet: &CurrentPlanet) -> (Option<Vec3>, f32) {
    let ease = |k: f32| k * k * (3.0 - 2.0 * k);
    let r = planet.radius;
    let k = f.through(Craterpillar);
    // up out of the crust, over, and in again
    let over = |t: f32| {
        let u = t / ARCH.2;
        let on = sphere::offset_dir(f.aim, flat(f.way, f.aim), ARCH.0 * u, r);
        (on, if u < 1.0 { 4.0 * ARCH.1 * u * (1.0 - u) } else { -(u - 1.0) * 14.0 })
    };
    match (f.step, f.does(Craterpillar)) {
        // it comes up out of the ground the first time, all the way, stands there and looks about;
        // and dives into it the second
        (Step::Enter, _) if f.phase == 0 => {
            // (its nose is through on the stroke)
            let up = ((f.t - STROKE + 0.10) / 0.62).clamp(0.0, 1.0);
            let falls = ((f.t - TOPPLES.0) / (TOPPLES.1 - TOPPLES.0)).clamp(0.0, 1.0);
            let on = sphere::offset_dir(f.mark, flat(f.way, f.mark), TOWER.1 * falls.powf(1.3), r);
            (Some(on), -DEEP + (DEEP + TOWER.0) * (1.0 - (1.0 - up).powi(3)) - TOWER.0 * falls * falls)
        }
        (Step::Enter, _) if f.phase == 1 => {
            let on = sphere::offset_dir(f.mark, flat(f.way, f.mark), 10.0 * k, r);
            (Some(on), if k < 0.55 { 4.0 * 3.8 * (k / 0.55) * (1.0 - k / 0.55) } else { -DEEP * (k - 0.55) / 0.45 })
        }
        // the last time, it is only the head that comes up
        (Step::Enter, _) => (Some(f.mark), -DEEP * (1.0 - ease((k / 0.30).min(1.0)))),
        (Step::Warn, Does::Bloom) => {
            let deep = if k < 0.86 { DEEP } else { DEEP * (1.0 - ease((k - 0.86) / 0.14)) };
            (Some(f.mark.slerp(f.aim, ease((k / 0.86).min(1.0))).normalize()), -deep)
        }
        (Step::Strike, Does::Bloom) => {
            let (on, high) = over(f.t);
            (Some(on), high)
        }
        // its head is in the ground up to the ears, and it pulls
        (Step::Strike | Step::Warn, Does::Stuck) => (Some(over(ARCH.2).0), -1.1 + 0.16 * (f.t * 19.0).sin() * (f.t * 2.6).sin().max(0.0)),
        (Step::Rest, Does::Stuck) => (Some(over(ARCH.2).0), -1.1 - (DEEP - 1.1) * ease(k)),
        // (beating time; running away)
        (_, Does::Choir) => (None, 0.9 * (PI * (f.clock / (NOTE_SECS * 3.0)).fract()).sin()),
        (_, Does::Alone) => (None, 1.3 * (PI * (f.clock / 0.62).fract()).sin()),
        _ => (None, 0.0),
    }
}

/// Nose first, up over the top and down again.
pub(super) fn facing(f: &Fight, was: Quat, up: Vec3, gone: Vec3, dt: f32) -> Quat {
    let does = f.does(Craterpillar);
    let steep = gone.dot(up) / gone.length().max(1.0e-4);
    if gone.length() > 2.0 * dt && steep.abs() > 0.12 && !matches!(does, Does::Choir | Does::Alone | Does::Stuck) {
        let nose = gone.normalize();
        // (straight up there is no flat to it: it goes on facing the way it was going)
        let side = nose.cross(up).normalize_or(f.way.cross(up));
        let want = Quat::from_mat3(&Mat3::from_cols(side, side.cross(nose), -nose));
        return was.slerp(want, 1.0 - (-14.0 * dt).exp());
    }
    match does {
        Does::Stuck => {
            // straight down, up to its ears
            let nose = -up;
            let side = flat(f.way, up).cross(up);
            let want = Quat::from_mat3(&Mat3::from_cols(side, side.cross(nose), -nose));
            was.slerp(want, 1.0 - (-9.0 * dt).exp())
        }
        Does::Alone | Does::Choir => horde::come_round(was, up, f.way, 2.0, dt),
        _ => {
            let go = if gone.length() > dt { flat(gone, up) } else { flat(f.way, up) };
            was.slerp(sphere::frame_quat(up, go), 1.0 - (-7.0 * dt).exp())
        }
    }
}

pub(super) fn threats(f: &Fight, dir: Vec3, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(Craterpillar), f.whole(Craterpillar));
    match (f.step, f.does(Craterpillar)) {
        // (its body is what hurts, when it comes down there)
        (Step::Warn, Does::Charge) => {
            out.push(Threat::coming(Shape::Stripe { from: dir, way: f.way, start: 1.8, long: CHARGE.1, half: CHARGE_HALF }, left, whole));
        }
        (Step::Strike, Does::Charge) => out.push(Threat::during(Shape::Disc { at: dir, r: CHARGE_HALF, hole: 0.0 }).high(2.4)),
        (Step::Strike, Does::Coil) => {
            out.push(Threat::once(Shape::Disc { at: f.aim, r: COIL.1, hole: 0.0 }, left, whole).high(2.0).worth(1.3).throws(8.0, 4.0));
        }
        (Step::Warn, Does::Bloom) => {
            out.push(Threat::once(Shape::Disc { at: f.aim, r: BLOOM_R, hole: 0.0 }, left, whole).worth(1.35).throws(11.0, 6.0));
        }
        _ => {}
    }
}

/// How wide a helmet of the choir has its mouth open (as `horde::Act::bite` counts): all the way as it
/// comes down on its note, and shut again before the next one's.
pub fn sings(p: &Part) -> f32 {
    if p.from == p.to { 0.38 + 0.62 * (p.t / 0.42).min(1.0) } else { 0.36 * (p.t / p.whole.max(0.01)).clamp(0.0, 1.0) }
}

/// Where a helmet is going to come down.
pub(super) fn landing(p: &Part) -> Option<Threat> {
    (p.from != p.to && p.whole == HOP_SECS).then(|| Threat::once(Shape::Disc { at: p.to, r: HOP_R, hole: 0.0 }, p.whole - p.t, p.whole).worth(0.5))
}

/// Soft while its back is out of the ground; and while anybody still sings, the head is not the one
/// to hit.
pub(super) fn guard(f: &Fight, e: &Enemy, g: &mut Guard) {
    match (f.step, f.does(Craterpillar)) {
        // (in the air it is all helmets)
        (_, Does::Bloom) => g.take = 0.6,
        (Step::Strike, Does::Stuck) => g.take = 2.2,
        (_, Does::Choir) => (g.take, g.floor) = (0.0, e.max_hp * ALONE),
        (_, Does::Alone) => g.take = 1.3,
        _ => {}
    }
}

/// The body, on every machine: every bead where the head has been, or on a hop of its own. (And
/// when the head is gone and they still hang on it, they go after it, one by one.)
#[allow(clippy::type_complexity)]
pub fn craterpillar_update(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    mut heads: Query<(Entity, &Enemy, &Fight, &mut CraterpillarHead)>,
    mut beads: Query<
        (Entity, &CraterpillarSegment, &mut Part, &mut Enemy, &mut Transform, &Mesh3d, &MeshMaterial3d<HordeMat>, &bevy::mesh::MeshTag, Has<Buried>),
        Without<CraterpillarHead>,
    >,
    mut gone: MessageWriter<crate::orbit::Gone>,
) {
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut trails: std::collections::HashMap<Entity, (Vec<(Vec3, f32)>, bool)> = Default::default();
    for (id, e, f, mut head) in &mut heads {
        let high = track(f, &planet).1;
        if head.trail.is_empty() {
            // it has always been down there: a shaft of itself straight down
            head.trail.extend((0..TRAIL).map(|i| (e.dir, high - i as f32 * TRAIL_STEP)));
        }
        let front = head.trail[0];
        let far = ((front.0.angle_between(e.dir) * planet.radius).powi(2) + (front.1 - high).powi(2)).sqrt();
        // (a joiner's first look at it may be from anywhere)
        if far > 12.0 {
            head.trail.clear();
            head.trail.extend((0..TRAIL).map(|i| (e.dir, high - i as f32 * TRAIL_STEP)));
        } else if far > TRAIL_STEP {
            let n = (far / TRAIL_STEP) as usize;
            for k in 1..=n {
                let s = k as f32 * TRAIL_STEP / far;
                head.trail.push_front((front.0.slerp(e.dir, s).normalize(), front.1 + (high - front.1) * s));
            }
        }
        head.trail.truncate(TRAIL);
        let mut all = vec![(e.dir, high)];
        all.extend(head.trail.iter().copied());
        trails.insert(id, (all, f.is(Craterpillar, Does::Stuck, Step::Strike)));
    }

    for (id, seg, mut p, mut e, mut tf, mesh, mat, tag, buried) in &mut beads {
        let Some((trail, stuck)) = trails.get(&seg.head) else {
            if p.role == Role::Body {
                gone.write(crate::orbit::Gone {
                    mesh: mesh.0.clone(),
                    mat: mat.0.clone(),
                    tag: tag.clone(),
                    pos: tf.translation,
                    scale: seg.scale,
                    way: Vec3::ZERO,
                    heft: crate::orbit::Heft::Elite,
                    crit: false,
                    tint: crate::bits::GOLD,
                    body: crate::bits::lin(Craterpillar.def().color),
                    wait: ORBIT_HOLD[2] + 0.075 * (seg.idx + 1) as f32,
                    net: None,
                });
            }
            commands.entity(id).try_despawn();
            continue;
        };
        let high;
        if p.role == Role::Choir {
            let u = (p.t / p.whole.max(0.01)).clamp(0.0, 1.0);
            // (still in the ground until its cork pops)
            high = match p.from == p.to {
                true => 0.0,
                false if p.t <= 0.0 && p.whole == CORK_SECS => -4.0,
                // (from seat to seat is only a skip)
                false => 4.0 * HOP.1 * u * (1.0 - u) * (0.35 + 0.65 * (p.from.angle_between(p.to) * planet.radius / HOP.0).min(1.0)),
            };
            let size = seg.scale * SOLO;
            let dir = p.from.slerp(p.to, u).normalize_or(p.to);
            e.dir = dir;
            // down on its landing, long in the air
            let pat = if p.from == p.to { (1.0 - p.t / 0.22).max(0.0) * (p.t * 22.0).cos().max(-0.4) + ((p.t - p.whole + 0.28) / 0.28).clamp(0.0, 1.0) } else { 0.0 };
            let tall = 1.0 - 0.24 * pat + if p.from == p.to { 0.0 } else { 0.14 * (PI * u).sin() };
            tf.translation = planet.surface_point(dir) + dir * (high + size * 0.6 * tall);
            let way = toward(dir, p.to).or_else(|| toward(dir, p.from).map(|v| -v)).unwrap_or(tf.rotation * Vec3::NEG_Z);
            let want = sphere::frame_quat(dir, way) * Quat::from_rotation_x(0.35 * (1.0 - 2.0 * u));
            tf.rotation = tf.rotation.slerp(want, 1.0 - (-10.0 * dt).exp());
            tf.scale = Vec3::new(size / tall.sqrt(), size * tall, size / tall.sqrt());
            e.scale = size * 0.95;
        } else {
            // so far down the string, by what is strung on it before this one
            let head = Craterpillar.def().scale;
            let along = (0..=seg.idx).map(|i| 0.55 * (girth(i) + if i == 0 { head * 0.86 } else { girth(i - 1) })).sum::<f32>();
            let (dir, h, ahead) = on_the_string(trail, along, planet.radius);
            // a wave going down it: it ripples, it does not slide
            let phase = now * if *stuck { 9.0 } else { 3.9 } - seg.idx as f32 * 0.8;
            let ripple = phase.sin();
            let lift = if h < -0.5 { 0.0 } else { (ripple * 0.5 + 0.5) * 0.13 * seg.scale };
            high = h + lift;
            let pos = planet.surface_point(dir) + dir * (high + seg.scale * 0.6);
            let nose = (planet.surface_point(ahead.0) + ahead.0 * (ahead.1 + lift + seg.scale * 0.6) - pos).try_normalize().unwrap_or_else(|| sphere::tangent_frame(dir).0);
            let side = nose.cross(dir).try_normalize().unwrap_or_else(|| tf.rotation * Vec3::X);
            let base = Quat::from_mat3(&Mat3::from_cols(side, side.cross(nose), -nose));
            let sy = 1.0 + ripple * 0.10;
            e.dir = dir;
            tf.translation = pos;
            tf.rotation = base * Quat::from_rotation_z(ripple * 0.18) * Quat::from_rotation_y((phase - 1.57).sin() * 0.12);
            tf.scale = Vec3::new(seg.scale / sy.sqrt(), seg.scale * sy, seg.scale / sy.sqrt());
            e.flash = crate::enemies::fade(e.flash, dt);
        }
        p.high = high;
        let under = high < -1.0;
        if under != buried {
            if under {
                commands.entity(id).try_insert(Buried { timer: f32::INFINITY });
            } else {
                commands.entity(id).try_remove::<Buried>();
            }
        }
    }
}

/// The place so many metres down the string: the ground there, the height, and a place just ahead.
fn on_the_string(trail: &[(Vec3, f32)], along: f32, radius: f32) -> (Vec3, f32, (Vec3, f32)) {
    let mut left = along;
    for w in trail.windows(2) {
        let (a, b) = (w[0], w[1]);
        let long = ((a.0.angle_between(b.0) * radius).powi(2) + (a.1 - b.1).powi(2)).sqrt();
        if long >= left && long > 1.0e-4 {
            let s = left / long;
            return (a.0.slerp(b.0, s).normalize(), a.1 + (b.1 - a.1) * s, a);
        }
        left -= long;
    }
    let end = trail[trail.len() - 1];
    (end.0, end.1, trail[trail.len().saturating_sub(2)])
}

/// HOST: how much a helmet hurts to run into while it hangs on the string.
pub fn beads_bite(time: Res<Time>, heads: Query<(&Enemy, &Fight), With<CraterpillarHead>>, mut beads: Query<(&mut Enemy, &Part), Without<CraterpillarHead>>) {
    let dt = time.delta_secs();
    for (mut e, p) in &mut beads {
        if p.role != Role::Body {
            continue;
        }
        let Ok((head, f)) = heads.get(p.boss) else { continue };
        // a wall: it is no use to walk into it. (Stuck, it only wriggles.)
        let soft = matches!(f.does(Craterpillar), Does::Stuck) || f.step == Step::Enter;
        (e.damage, e.speed) = (if soft { 0.0 } else { head.damage * 0.55 }, 1.0);
        e.contact_cd = (e.contact_cd - dt).max(0.0);
        // (nobody can knock one off the string)
        (e.knock, e.hp, e.max_hp) = (Vec3::ZERO, 1.0e6, 1.0e6);
    }
}
