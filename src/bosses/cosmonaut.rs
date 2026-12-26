//! THE HOLLOW COSMONAUT, the Dark Moon: the first man here. He walked round it once to see what
//! there was, and called home to say so, and nobody said anything; so he walked round it again.
//! What is walking now is eight metres of empty suit with a small television for a face, and it
//! has been transmitting ever since. Every few steps it stops, and waits for an answer.
//!
//! He is not your enemy. He has never once looked at you.
//!
//! 1. *The long walk.* Straight on, round the world. Whatever he steps on is gone. He can only be
//!    hurt from in front, in the light of his own screen: run ahead of him, and turn round.
//! 2. *Nobody there.* He stops, and tears the air open to see whether somebody is behind it. It is
//!    The Static, early; and it goes for him as well. Every one of it that is cleared off his legs
//!    makes his picture a little clearer.
//! 3. *The fall.* On his heartbeat the ground lets go: for one beat in four, down is where he is.
//!    Be in the air on that beat, and you go where you like. Be on the ground, and you go to him.
//! 4. *The answer.* At nothing left he does not die. He sits down, and his television shows a
//!    telephone, and everything on the planet stops ([`Hush`]). He waits as long as it takes.

use super::arena::{Arena, Me};
use super::*;
use crate::content::enemies::BossKind::HollowCosmonaut;
use crate::interact::Thing;
use crate::netenemy::NetEnemy;

/// Seconds to a beat of his heart, and to a step.
pub const BEAT: f32 = 0.8;
pub const STEP: f32 = 1.2;

const WALK: Move = m(Does::Walk, STEP, 0.0, 0.0);
const FALL: Move = m(Does::Fall, BEAT * 3.0, BEAT, 0.0);

pub const PHASES: [Phase; 4] = [
    Phase {
        name: "",
        until: 0.70,
        enter: 1.6,
        moves: &[
            WALK, WALK, WALK, WALK, WALK, WALK,
            m(Does::Listen, 0.0, 3.0, 0.0),
            WALK, WALK, WALK, WALK, WALK, WALK,
            m(Does::Call, 1.2, 1.8, 0.6),
        ],
        round: 14,
    },
    Phase { name: "NOBODY THERE", until: 0.42, enter: 3.2, moves: &[m(Does::Nobody, 0.0, 9.0, 0.0), m(Does::Call, 1.2, 1.8, 0.4)], round: 2 },
    Phase { name: "THE FALL", until: 0.004, enter: 2.4, moves: &[FALL, FALL, FALL, FALL, m(Does::Listen, 0.0, BEAT * 4.0, 0.0)], round: 5 },
    // (it says nothing: there is nothing to say)
    Phase { name: "", until: 0.0, enter: 2.2, moves: &[m(Does::Kneel, 4.4, 0.0, 0.0), m(Does::Wait, 0.0, FOREVER, 0.0), m(Does::Leave, 0.0, LEAVES, 1.0)], round: 3 },
];
/// Which of the last phase's moves an answer sets off.
pub const LEAVE: u8 = 2;
/// How long he takes to go, once somebody has answered.
pub const LEAVES: f32 = 19.0;

/// The telephone on his screen, among the things a hand can be laid on; and how near you have to
/// go to him.
pub const ANSWER: Thing = Thing(33);
pub const ANSWER_REACH: f32 = 5.5;

/// How long a step is, how far to the side of him each boot comes down, and how much is under it.
/// When he stops, it takes him this long to bring his feet together.
pub const CLOSES: f32 = 0.8;
pub const STRIDE: f32 = 4.3;
pub const HIP: f32 = 1.25;
pub const BOOT_R: f32 = 2.6;
/// The light of his screen on the ground in front of him: how far it reaches, and how far to
/// either side. Only somebody who stands in it can hurt him while he walks.
pub const SCREEN: (f32, f32) = (15.0, 0.62);
/// A call goes out from him along the ground.
const CALL: (f32, f32, f32) = (12.0, 1.4, 0.8);
/// The fall: how fast the ground slides, for how much of the beat, from how far; and what his
/// hands close on.
const PULL: (f32, f32, f32) = (15.0, 0.62, 60.0);
pub const HANDS_R: f32 = 4.6;

/// Nobody there: how many he has to be rid of (and more for a squad), how many hold on to him at
/// once, how many come for you meanwhile.
const GHOSTS: (usize, usize, usize, usize) = (12, 5, 7, 9);
/// Where he tears the air, how far off.
const TEAR_M: f32 = 5.6;
/// ...and between which seconds of his stopping: his hand goes up, and comes down.
pub const RIPS: (f32, f32) = (1.25, 1.95);

/// Everything on the planet stops while he waits, on every machine: worked out there from what he
/// is doing (`hush`).
#[derive(Resource, Default)]
pub struct Hush(pub bool);

/// Run condition: nothing has asked for silence.
pub fn loud(hush: Option<Res<Hush>>) -> bool {
    hush.is_none_or(|h| !h.0)
}

pub fn hush(q: Query<(&Boss, &Fight)>, mut hush: ResMut<Hush>) {
    let now = q.iter().any(|(b, f)| b.kind == HollowCosmonaut && f.phase == 3);
    if hush.0 != now {
        hush.0 = now;
    }
}

/// HOST: those of The Static that have hold of him, and how many are still to come.
#[derive(Component, Default)]
pub struct Grip {
    held: Vec<Entity>,
    to_come: usize,
    many: usize,
    next: f32,
    loose: f32,
}

/// One of them, on its way to his legs or on them.
#[derive(Component)]
pub struct Clings {
    boss: Entity,
    slot: u8,
}

/// Which foot is in the air, or came down last: 1 his right, -1 his left.
pub fn foot(f: &Fight) -> f32 {
    if f.extra as i32 % 2 == 0 { 1.0 } else { -1.0 }
}

/// How far this step takes him: the first after he has stood still is only half of one.
pub fn advance(f: &Fight) -> f32 {
    if f.at == 0 || f.at == 7 { STRIDE * 0.5 } else { STRIDE }
}

/// Where the boot that is in the air comes down: half a step ahead of where he will be.
fn footfall(f: &Fight, dir: Vec3, radius: f32) -> Vec3 {
    let (on, ahead) = walked(dir, f.way, advance(f) + STRIDE * 0.5, radius);
    sphere::offset_dir(on, ahead.cross(on), HIP * foot(f), radius)
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    let radius = w.planet.radius;
    // he touches nobody. It is what he does without noticing
    me.e.speed = 0.0;
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) => {
            me.f.mark = here;
            match me.f.phase {
                0 => {
                    // straight on, and past you: he is not here for you
                    me.f.way = Quat::from_axis_angle(here, 0.16) * me.f.way;
                    me.f.extra = 1.0;
                }
                1 => {
                    me.f.aim = sphere::offset_dir(here, me.f.way, TEAR_M, radius);
                    let many = GHOSTS.0 + GHOSTS.1 * w.souls.len().saturating_sub(1);
                    w.commands.entity(me.id).insert(Grip { to_come: many, many, next: 2.4, loose: 2.0, ..default() });
                }
                2 => {
                    w.commands.entity(me.id).remove::<Grip>();
                }
                _ => {}
            }
        }
        (Step::Warn, Does::Walk) => {
            me.f.extra = (me.f.extra + 1.0) % 64.0;
            me.f.aim = footfall(me.f, here, radius);
        }
        _ => {}
    }
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    match (me.f.step, me.f.does(me.kind)) {
        // he comes over the horizon walking, and has never stopped but to listen
        (Step::Warn, Does::Walk) => {
            let pace = advance(me.f) / STEP;
            me.go(&w.planet, pace);
        }
        // (the other boot comes up beside the one that is down)
        (Step::Strike, Does::Listen) | (Step::Warn, Does::Call) if me.f.phase == 0 && me.f.t < CLOSES => me.go(&w.planet, STRIDE * 0.5 / CLOSES),
        (Step::Enter | Step::Strike | Step::Warn | Step::Rest, Does::Nobody | Does::Call) if me.f.phase == 1 => nobody(me, w),
        // he has gone up. There is nobody to have been beaten, but the way home is open
        (Step::Rest, Does::Leave) if !w.run.boss_dead => {
            w.run.boss_dead = true;
            w.run.boss_kills += 1;
            w.gone_home(me.id, me.e.dir);
        }
        _ => {}
    }
}

/// The Static comes out of the tear: some for you, and some for him.
fn nobody(me: &mut Me, w: &mut Arena) {
    let sc = Scaling::for_run(&w.run, w.souls.len().max(1));
    let share = me.e.max_hp * (PHASES[0].until - PHASES[1].until);
    let alive = w.crowd.iter().filter(|e| e.kind == EnemyKind::Ghost).count();
    let Ok(mut grip) = w.grips.get_mut(me.id) else { return };
    let before = grip.held.len();
    grip.held.retain(|id| w.crowd.get(*id).is_ok_and(|e| e.hp > 0.0));
    // every one that lets go of him is a line of his picture
    let cleared = before - grip.held.len();
    me.e.hp -= share * cleared as f32 / grip.many.max(1) as f32;
    if grip.to_come == 0 && grip.held.is_empty() {
        me.e.hp = me.e.max_hp * PHASES[1].until;
    }
    (grip.next, grip.loose) = (grip.next - me.dt, grip.loose - me.dt);
    let mut rng = rand::thread_rng();
    if grip.next <= 0.0 && grip.to_come > 0 && grip.held.len() < GHOSTS.2 {
        (grip.next, grip.to_come) = (0.75, grip.to_come - 1);
        let id = crate::enemies::spawn_enemy_at(&mut w.commands, &w.assets, &w.planet, EnemyKind::Ghost, me.f.aim, false, &sc, &mut rng);
        let slot = (grip.many - grip.to_come) as u8;
        w.commands.entity(id).insert((Clings { boss: me.id, slot }, crate::bestiary::SelfSteered));
        grip.held.push(id);
    }
    if grip.loose <= 0.0 && alive < GHOSTS.2 + GHOSTS.3 && alive < sc.live_cap {
        grip.loose = 1.1;
        let beside = sphere::offset_dir(me.f.aim, me.f.way, rng.gen_range(-0.8..0.8), w.planet.radius);
        crate::enemies::spawn_enemy_at(&mut w.commands, &w.assets, &w.planet, EnemyKind::Ghost, beside, false, &sc, &mut rng);
    }
}

/// HOST: they go for his legs, and hold on.
#[allow(clippy::type_complexity)]
pub fn cling(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    bosses: Query<(&Enemy, &Fight, &Transform), (With<Boss>, Without<Clings>)>,
    mut q: Query<(Entity, &mut Enemy, &mut Transform, &Clings)>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    for (id, mut e, mut tf, c) in &mut q {
        let Some((him, f, at)) = bosses.get(c.boss).ok().filter(|(_, f, _)| f.phase == 1) else {
            // he has shaken them off, and there is somebody else to go for
            commands.entity(id).remove::<(Clings, crate::bestiary::SelfSteered)>();
            continue;
        };
        crate::enemies::tick_enemy(&mut e, dt);
        let side = if c.slot % 2 == 0 { 1.0 } else { -1.0 };
        let a = c.slot as f32 * 2.399;
        let leg = sphere::offset_dir(him.dir, f.way.cross(him.dir), HIP * side, planet.radius);
        let (x, z) = sphere::tangent_frame(leg);
        let to = sphere::offset_dir(leg, x * a.cos() + z * a.sin(), 1.35, planet.radius);
        let far = sphere::arc_dist(e.dir, to, planet.radius);
        e.dir = sphere::step_toward(e.dir, to, far.min(5.5 * dt) / planet.radius);
        crate::enemies::animate_crowd(&mut e, &mut tf, &planet, at.translation, if far > 0.1 { 5.5 } else { 0.0 }, dt, now);
    }
}

pub(super) fn track(f: &Fight) -> (Option<Vec3>, f32) {
    match (f.step, f.does(HollowCosmonaut)) {
        (Step::Strike, Does::Leave) => (None, rises(f.t)),
        (Step::Rest, Does::Leave) => (None, rises(LEAVES)),
        _ => (None, 0.0),
    }
}

/// He lets go of the ground: slowly, then as if he had never been heavy.
pub fn rises(t: f32) -> f32 {
    let u = (t - LIFTS).max(0.0);
    0.35 * u * u + 0.055 * u * u * u
}
/// How long after the answer that is; when his lamp comes on; when he looks up, at whoever it was;
/// and when he looks up.
pub const LIFTS: f32 = 9.4;
pub const LAMP: f32 = 1.4;
pub const LOOKS: f32 = 3.8;
pub const SKY: f32 = 6.6;

pub(super) fn threats(f: &Fight, dir: Vec3, out: &mut Vec<Threat>) {
    let (left, whole) = (f.left(HollowCosmonaut), f.whole(HollowCosmonaut));
    match (f.step, f.does(HollowCosmonaut)) {
        (Step::Warn, Does::Walk) => out.push(Threat::once(Shape::Disc { at: f.aim, r: BOOT_R, hole: 0.0 }, left, whole).worth(1.4).throws(5.0, 5.0)),
        (Step::Warn, Does::Call) => out.push(Threat::coming(Shape::Wave { at: dir, r: 3.0, deep: CALL.1, pace: CALL.0 }, left, whole).high(CALL.2)),
        (Step::Strike, Does::Call) => {
            out.push(Threat::during(Shape::Wave { at: dir, r: 3.0 + CALL.0 * f.t, deep: CALL.1, pace: CALL.0 }).high(CALL.2).worth(0.8));
        }
        // (the ground lets go of nobody's bones. It is his hands, and they close on the fourth beat)
        (Step::Warn | Step::Strike, Does::Fall) => {
            let left = if f.step == Step::Warn { left + BEAT } else { left };
            out.push(Threat::once(Shape::Disc { at: dir, r: HANDS_R, hole: 0.0 }, left, BEAT * 4.0).worth(1.3).throws(6.0, 7.0));
        }
        _ => {}
    }
}

/// Seconds since somebody answered him.
pub fn since_answered(f: &Fight) -> Option<f32> {
    match f.step {
        _ if f.phase != 3 || f.does(HollowCosmonaut) != Does::Leave => None,
        Step::Strike => Some(f.t),
        Step::Rest => Some(LEAVES + f.t),
        _ => Some(0.0),
    }
}

/// The light of his screen, while that is what it takes.
pub fn screen(f: &Fight, dir: Vec3) -> Option<Shape> {
    (f.phase == 0).then_some(Shape::Wedge { at: dir, way: f.way, long: SCREEN.0, half: SCREEN.1 })
}

pub(super) fn guard(f: &Fight, e: &Enemy, g: &mut Guard) {
    match f.phase {
        0 => g.light = screen(f, e.dir),
        // there is nothing in there to hit. There is only what is holding on to it
        1 | 3 => g.take = 0.0,
        _ => {}
    }
}

/// Is this the beat the ground lets go on, and how hard does it slide?
pub fn slides(f: &Fight) -> f32 {
    if !f.is(HollowCosmonaut, Does::Fall, Step::Strike) || f.t > PULL.1 {
        return 0.0;
    }
    let k = f.t / PULL.1;
    PULL.0 * (k / 0.12).min(1.0) * ((1.0 - k) / 0.25).min(1.0)
}

/// Every machine, for the bodies it moves (the host all of them and the horde, a joiner his own):
/// on the beat, whoever has his feet on the ground goes to him, and whoever has not goes where he
/// likes.
pub fn fall(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    fights: Query<(&Boss, &Enemy, &Fight)>,
    mut people: Query<(&mut Player, Option<&PlayerState>)>,
    mut horde: Query<&mut Enemy, (Without<Boss>, Without<Part>, Without<NetEnemy>, Without<crate::interact::Pot>)>,
    mut ledger: ResMut<Ledger>,
) {
    let dt = time.delta_secs();
    for (_, him, f) in fights.iter().filter(|(b, ..)| b.kind == HollowCosmonaut) {
        let speed = slides(f);
        if speed <= 0.0 || dt <= 0.0 {
            continue;
        }
        for (mut p, ps) in &mut people {
            let far = sphere::arc_dist(p.dir, him.dir, planet.radius);
            if ps.is_some_and(|ps| ps.dead) || far > PULL.2 {
                continue;
            }
            if p.grounded || p.height < 0.15 {
                let to = toward(p.dir, him.dir).unwrap_or(Vec3::ZERO);
                p.vel_t = to * speed.min((far - 1.6).max(0.0) / dt);
                ledger.fell += 1;
            } else {
                // (nothing pulls him anywhere: he hangs there)
                p.vel_r = p.vel_r.max(-0.6);
            }
        }
        for mut e in &mut horde {
            let far = sphere::arc_dist(e.dir, him.dir, planet.radius);
            if e.hover < 0.5 && far < 26.0 {
                e.dir = sphere::step_toward(e.dir, him.dir, (speed * 0.8 * dt).min((far - 1.2).max(0.0)) / planet.radius);
            }
        }
    }
}
