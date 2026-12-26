//! THE HOLLOW COSMONAUT, the Dark Moon: the first man here. He walked round it once to see what
//! there was, and called home to say so, and nobody said anything; so he walked round it again.
//! What is walking now is eight metres of empty suit with a small television for a face, and it
//! has been transmitting ever since. Every few steps it stops, and waits for an answer.
//!
//! He is not your enemy. He has never once looked at you.
//!
//! 1. *The long walk.* Straight on, round the world. Whatever he steps on is gone. He can only be
//!    hurt from in front, in the light of his own screen: run ahead of him, and turn round. And
//!    whoever else gets into that light stops where he is, and watches television.
//! 2. *Nobody there.* He stops, and tears the air open to see whether somebody is behind it. It is
//!    The Static, early; and it goes for him as well. Every one of it that is cleared off his legs
//!    makes his picture a little clearer.
//! 3. *The fall.* On his heartbeat the ground lets go: for one beat in four, down is where he is.
//!    Be in the air on that beat, and you go where you like. Be on the ground, and you go to him.
//! 4. *The answer.* At nothing left he does not die. He sits down, and his television shows a
//!    telephone, and everything on the planet stops ([`Hush`]). He waits as long as it takes.

use super::arena::{Arena, Me};
use super::*;
use crate::arsenal::{Disc, Meatball, Repulsor, Wisp, YoYoBody};
use crate::combat::{Beam, Drone, Projectile};
use crate::content::enemies::BossKind::HollowCosmonaut;
use crate::enemies::{AimLine, Beamer, EnemyProjectile, MortarShell, Stunned, Telegraph};
use crate::interact::Thing;
use crate::items::{OrbitChunk, Singularity, TrailPatch};
use crate::milo::{Milo, MiloPart};
use crate::netenemy::NetEnemy;
use crate::planet::PropCollider;
use crate::ui::coop_hud::CoopHudRoot;
use crate::ui::hud::{HudRoot, PromptBox};
use crate::ui::radio::RadioRoot;
use crate::ui::Taken;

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
    Phase { name: "NOBODY THERE", until: 0.36, enter: 3.2, moves: &[m(Does::Nobody, 0.0, 9.0, 0.0), m(Does::Call, 1.2, 1.8, 0.4)], round: 2 },
    Phase { name: "THE FALL", until: 0.004, enter: 2.4, moves: &[FALL, FALL, FALL, FALL, m(Does::Listen, 0.0, BEAT * 4.0, 0.0)], round: 5 },
    // (it says nothing: there is nothing to say)
    Phase { name: "", until: 0.0, enter: 3.2, moves: &[m(Does::Kneel, 4.4, 0.0, 0.0), m(Does::Wait, 0.0, FOREVER, 0.0), m(Does::Leave, 0.0, LEAVES, 1.0)], round: 3 },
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
/// ...and what a blow from there comes to.
const IN_THE_LIGHT: f32 = 2.4;
/// Every time he stops and nobody answers, something goes out of him, and more every time: so much of
/// him for every second since he came. (Whoever is here with nothing much in his hands has only to
/// stay in the light, and on his feet.)
const TIRES: f32 = 0.0007;
/// A call goes out from him along the ground.
const CALL: (f32, f32, f32) = (12.0, 1.4, 0.8);
/// The fall: how fast the ground slides, for how much of the beat, from how far; and what his
/// hands close on.
const PULL: (f32, f32, f32) = (15.0, 0.62, 60.0);
/// The horde has nothing to hold on to, and never learns the beat: it goes so much faster than a man.
const SPILLS: f32 = 1.6;
pub const HANDS_R: f32 = 4.6;

/// Nobody there: how many he has to be rid of (and more for a squad), how many hold on to him at
/// once, how many come for you meanwhile.
const GHOSTS: (usize, usize, usize, usize) = (12, 5, 7, 9);
/// Where he tears the air, how far off.
const TEAR_M: f32 = 5.6;
/// ...and between which seconds of his stopping: his hand goes up, and comes down.
pub const RIPS: (f32, f32) = (1.25, 1.95);

/// Everything on the planet stops while he waits, on every machine: worked out there from what he
/// is doing (`hush`). It goes on for a little after he is gone: nobody has moved yet.
#[derive(Resource, Default)]
pub struct Hush(pub bool, f32);
/// ...for so long.
const STILL: f32 = 3.2;

/// Run condition: nothing has asked for silence.
pub fn loud(hush: Option<Res<Hush>>) -> bool {
    hush.is_none_or(|h| !h.0)
}

/// Whatever is on its way to one of us: it will not get there.
type Theirs = Or<(With<Telegraph>, With<EnemyProjectile>, With<MortarShell>, With<AimLine>)>;
/// Whatever one of us has in the air. It would hang there for as long as he waits, a beam right
/// across the picture; what goes round a man comes back to him when it is over.
type Ours = Or<(
    Or<(With<Beam>, With<Projectile>, With<Drone>, With<Meatball>, With<Repulsor>, With<Disc>, With<Wisp>, With<YoYoBody>)>,
    Or<(With<OrbitChunk>, With<Singularity>, With<TrailPatch>)>,
)>;

/// Every machine: does he sit there, and is it still quiet after him?
#[allow(clippy::type_complexity)]
pub fn hush(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    q: Query<(&Boss, &Fight)>,
    mut hush: ResMut<Hush>,
    flying: Query<Entity, Or<(Theirs, Ours)>>,
    mut horde: Query<(&mut Enemy, Option<&mut Beamer>), Without<Boss>>,
) {
    let is = q.iter().any(|(b, f)| b.kind == HollowCosmonaut && f.phase == 3);
    // (somebody who walked out on him is not followed by it to another world)
    let still = if planet.is_changed() { 0.0 } else { hush.1 - time.delta_secs() };
    let left = if is { STILL } else { still.max(0.0) };
    if left > 0.0 && !hush.0 {
        flying.iter().for_each(|e| commands.entity(e).try_despawn());
        for (mut e, aims) in &mut horde {
            // (or whoever was hit last would stand there white from head to foot)
            e.flash = 0.0;
            // (and whoever was taking aim starts again from the beginning, so that it can be seen)
            if let Some(mut b) = aims.filter(|b| b.charging > 0.0) {
                (b.charging, b.target) = (0.0, None);
            }
        }
    }
    if hush.0 != (left > 0.0) || hush.1 != left {
        *hush = Hush(left > 0.0, left);
    }
}

/// A piece of the glass where nothing is to be printed just now.
#[derive(Component)]
pub struct Margin;

/// Every machine with a picture. What is written on the inside of a helmet is about a fight, and there
/// is none: he takes it off. It goes past him on both sides, as it does at the end of a run
/// (`ui::hud::helmet`, which has only just said how big it is), and he has it on again by the time the
/// others move. One thing is left in front of him, and that is the key.
///
/// (And the radio has nothing to say until there is an answer: that is the one thing it says, and it says
/// it in the middle, wherever there may have been room for the last thing it said: both sides of the
/// glass are taken until then.)
#[allow(clippy::type_complexity)]
pub fn helmet_off(
    mut commands: Commands,
    time: Res<Time<Real>>,
    hush: Res<Hush>,
    feel: Res<crate::ui::kit::Feel>,
    him: Query<(&Boss, &Fight)>,
    mut roots: Query<(&mut UiTransform, &mut Visibility), (Or<(With<HudRoot>, With<CoopHudRoot>)>, Without<PromptBox>, Without<RadioRoot>)>,
    mut key: Query<&mut Visibility, (With<PromptBox>, Without<RadioRoot>)>,
    mut radio: Query<(&mut UiTransform, &mut Visibility), With<RadioRoot>>,
    margins: Query<Entity, With<Margin>>,
    // (how far off it is; and whether it is we who hid it, or somebody with a camera)
    (mut off, mut ours, mut silent): (Local<f32>, Local<bool>, Local<bool>),
) {
    let dt = time.delta_secs().min(feel.step);
    let was = *off;
    *off = (was + if hush.0 { dt / 1.1 } else { -dt / 0.5 }).clamp(0.0, 1.0);
    if was <= 0.0 && *off <= 0.0 {
        return;
    }
    let gone = *off >= 1.0;
    if gone && margins.is_empty() {
        for (left, right) in [(Val::ZERO, Val::Auto), (Val::Auto, Val::ZERO)] {
            let side = Node { position_type: PositionType::Absolute, top: Val::ZERO, left, right, width: Val::Percent(22.0), height: Val::Percent(40.0), ..default() };
            commands.spawn((Margin, Taken, side, Pickable::IGNORE, StageScoped));
        }
    } else if !gone {
        margins.iter().for_each(|e| commands.entity(e).try_despawn());
    }
    for (mut tf, mut v) in &mut roots {
        if gone {
            *ours |= *v != Visibility::Hidden;
            v.set_if_neq(Visibility::Hidden);
        } else if *ours {
            v.set_if_neq(Visibility::Inherited);
        }
        if !gone && feel.shake > 0.01 {
            tf.scale *= 1.0 + 0.95 * *off * *off;
        }
    }
    for mut v in &mut key {
        // (a page over it still hides it: `ui::hud::hide_mid_hud_under_panels`)
        if gone && *ours && *v == Visibility::Inherited {
            *v = Visibility::Visible;
        } else if !gone && *v == Visibility::Visible {
            *v = Visibility::Inherited;
        }
    }
    *ours &= gone;
    let waits = him.iter().any(|(b, f)| b.is_done() && f.does(b.kind) != Does::Leave);
    for (mut tf, mut v) in &mut radio {
        let quiet = gone && waits;
        if quiet && *v != Visibility::Hidden {
            (*silent, *v) = (true, Visibility::Hidden);
        } else if !quiet && std::mem::take(&mut *silent) {
            *v = Visibility::Inherited;
        }
        // (it is in a corner of its own, and goes out over the top)
        let up = if waits && feel.shake > 0.01 { Val2::px(0.0, -260.0 * *off * *off) } else { Val2::ZERO };
        if tf.translation != up {
            tf.translation = up;
        }
    }
}

/// Whoever of the horde has got into the light of his screen, and stands there, and watches (or
/// stands round a telephone that somebody has picked up, and listens).
#[derive(Component)]
pub struct Watches;

/// Where all of them stop, whatever it was they were doing, and there is a truce: in the light of
/// his screen; and round the Party Line, for as long as somebody has the receiver in his hand.
pub fn spell(kind: BossKind, f: &Fight, dir: Vec3) -> Option<Shape> {
    match kind {
        HollowCosmonaut => screen(f, dir),
        BossKind::PartyLine => party_line::earshot(f, dir),
        _ => None,
    }
}

/// Does it hold this one? It has eyes and ears, and it stands on the ground.
fn gapes(spell: &Shape, e: &Enemy, planet: &CurrentPlanet) -> bool {
    e.hover < 2.0 && spell.depth(e.dir, Ground::bare(planet)) > 0.0
}

/// From where a weapon has eyes for one of them alone: wherever the horde stands and stares at him,
/// and the whole of what the Cosmonaut pulls on while the ground lets go. (He is the size of a
/// house, and there is always somebody nearer.) `combat::weapon_fire` asks.
#[derive(Resource, Default)]
pub struct Limelight(Vec<(Shape, Vec3)>, f32);
/// How far from him, in the fall.
const CALLED: f32 = 24.0;

impl Limelight {
    /// Which way it aims for whoever stands here.
    pub fn aim(&self, at: Vec3) -> Option<Vec3> {
        let up = at.normalize_or(Vec3::Y);
        self.0.iter().find_map(|&(from, him)| {
            let far = sphere::arc_dist(up, him, self.1);
            let in_it = match from {
                Shape::Wedge { way, long, half, .. } => far < long && toward(him, up).is_some_and(|to| to.angle_between(way) < half),
                Shape::Disc { r, .. } => far < r,
                _ => false,
            };
            toward(up, him).filter(|_| in_it)
        })
    }
}

/// Every machine: they have never seen anything like it. Whoever gets into the light of his screen
/// stops where he is and watches television, and for as long as he does there is a truce: he does
/// nothing to anybody, and no weapon goes for him (`combat::Foes`, `enemies::rebuild_hash`). So in
/// there, all that you carry goes for the one whose picture it is. The light is the place to be,
/// as long as you mind his boots; they spare nobody.
///
/// (And they have learned to stand still for a voice from a telephone before that, as he has.)
///
/// And when everything stops, so does whoever has a clock of his own: held the way the sky holds
/// them (`events::hold_everyone`), which each of them knows how to be.
#[allow(clippy::type_complexity)]
pub fn spellbound(
    mut commands: Commands,
    planet: Res<CurrentPlanet>,
    hush: Res<Hush>,
    him: Query<(&Boss, &Enemy, &Fight)>,
    mut q: Query<(Entity, &mut Enemy, Has<Watches>, Option<&mut Stunned>, Has<NetEnemy>), (Without<Boss>, Without<Part>, Without<crate::interact::Pot>)>,
    watchers: Query<(), With<Watches>>,
    mut limelight: ResMut<Limelight>,
) {
    let mut on: Vec<(Shape, Vec3)> = him.iter().filter_map(|(b, e, f)| Some((spell(b.kind, f, e.dir)?, e.dir))).collect();
    let still = on.clone();
    on.extend(him.iter().filter(|(b, _, f)| b.kind == HollowCosmonaut && f.phase == 2).map(|(_, e, _)| (Shape::Disc { at: e.dir, r: CALLED, hole: 0.0 }, e.dir)));
    if !(on.is_empty() && limelight.0.is_empty()) {
        *limelight = Limelight(on, planet.radius);
    }
    if still.is_empty() && watchers.is_empty() && !hush.0 {
        return;
    }
    for (id, mut e, had, stunned, streamed) in &mut q {
        let is = still.iter().any(|(spell, _)| gapes(spell, &e, &planet));
        if (is || hush.0 && e.kind != EnemyKind::OrbiterWisp) && !streamed {
            // (whoever attacks asks for this, today's and tomorrow's; it wears off by itself)
            match stunned {
                Some(mut s) => s.secs = s.secs.max(0.2),
                None => _ = commands.entity(id).try_insert(Stunned { secs: 0.2 }),
            }
        }
        if is && !streamed {
            e.slow = e.slow.max(0.9);
        }
        if is && !had {
            commands.entity(id).try_insert(Watches);
        } else if had && !is {
            commands.entity(id).try_remove::<Watches>();
        }
    }
}

/// They make room: he wants so much to sit down in, whoever goes to him so much round about him, and so
/// much to either side of his way. What flies would hang between the two of them and whoever looks on
/// (a man is looked at from nine metres behind his back): it goes further.
const ROOM: [(f32, f32, f32); 2] = [(3.8, 1.3, 1.3), (9.0, 11.5, 5.0)];
/// From further off than that nobody can be on his way to him.
const AISLE: f32 = 34.0;
/// The way begins that far behind his back: it is over his shoulder that the rest of us look on.
const BEHIND: f32 = 6.0;

/// Somebody who is held where he is: how wide he is, and does he fly?
#[derive(Clone, Copy)]
pub struct Held(pub f32, pub bool);

impl Held {
    pub fn of(e: &Enemy) -> Self {
        Held(e.scale * 0.5, e.hover > 2.0)
    }
}

/// How far whoever is at `at` would have to go, and which way, to be in nobody's: not where he sits,
/// not on one of us, and not between the two.
pub fn in_the_way(at: Vec3, Held(body, flies): Held, him: Vec3, men: &[Vec3], radius: f32) -> Vec3 {
    let (sits, about, aside) = ROOM[flies as usize];
    let off = |centre: Vec3, r: f32| {
        let short = (r + body - sphere::arc_dist(centre, at, radius)).max(0.0);
        toward(at, centre).map_or_else(|| sphere::tangent_frame(at).0, |to| -to) * short
    };
    let mut go = off(him, sits);
    for &man in men {
        let far = sphere::arc_dist(him, man, radius);
        let Some(along) = toward(him, man).filter(|_| far < AISLE) else { continue };
        go += off(man, about);
        let side = him.cross(along);
        let (x, y) = (at.dot(along).atan2(at.dot(him)) * radius, at.dot(side).clamp(-1.0, 1.0).asin() * radius);
        if x > 0.0 && x < far + BEHIND {
            go += flat(side, at) * (aside + body - y.abs()).max(0.0) * if y < 0.0 { -1.0 } else { 1.0 };
        }
    }
    go
}

/// How much of that he does in a frame: he is in no hurry, and he is there when the other sits down.
pub fn gives_way(at: Vec3, who: Held, him: Vec3, men: &[Vec3], radius: f32, dt: f32) -> (Vec3, f32) {
    let go = in_the_way(at, who, him, men, radius);
    let step = (go.length() * 2.6).min(if who.1 { 8.0 } else { 3.4 }) * dt;
    if go.length() < 0.05 { (at, 0.0) } else { (sphere::offset_dir(at, go.normalize(), step, radius), step) }
}

/// Self-check: wherever they stood, there is a way through to him by the time he sits; and his heart
/// beats four times, and harder every time, whatever a frame takes.
pub(super) fn self_check() -> Result<(), String> {
    for dt in [1.0 / 144.0, 1.0 / 60.0, 1.0 / 30.0, 0.05] {
        let mut beats = Vec::new();
        for (step, secs) in [(Step::Warn, BEAT * 3.0), (Step::Strike, BEAT)] {
            let mut f = Fight { phase: 2, step, ..Fight::new(Vec3::Y, Vec3::X) };
            while f.t < secs {
                beats.extend(Some(beat(HollowCosmonaut, &f, dt)).filter(|b| *b > 0.0));
                f.t += dt;
            }
        }
        if beats.len() != 4 || beats.windows(2).any(|b| b[1] <= b[0]) {
            return Err(format!("his heart should beat four times before the ground goes, at {dt:.3} s a frame: {beats:.1?}"));
        }
    }
    let (him, radius) = (Vec3::Y, 54.0);
    let men = [sphere::offset_dir(him, Vec3::X, 11.0, radius), sphere::offset_dir(him, Vec3::NEG_Z, 4.0, radius)];
    for (who, secs) in [(Held(0.5, false), 2.3), (Held(0.9, true), 5.0)] {
        for i in 0..240 {
            let mut at = sphere::offset_dir(him, Quat::from_rotation_y(i as f32 * 2.4) * Vec3::X, i as f32 * 0.06, radius);
            for _ in 0..(secs * 60.0) as usize {
                at = gives_way(at, who, him, &men, radius, 1.0 / 60.0).0;
            }
            let left = in_the_way(at, who, him, &men, radius).length();
            if left > 0.25 {
                return Err(format!("somebody still is in the way of him who waits, by {left:.2} m"));
            }
        }
    }
    // and wherever it is that he stops, on whichever evening, there is sky over him
    let planet = CurrentPlanet::from_kind(HollowCosmonaut.home());
    let crests = planet.terrain.ridge_spines(planet.radius);
    let mut hung = 0;
    for evening in 1..=3u64 {
        let rocks = crate::scenery::plan::plan(planet.kind, &planet.terrain, planet.radius, &crests, evening).solids;
        let over = |at: Vec3| rocks.iter().map(|c| (room(c), c)).filter(|((_, minds), _)| *minds > 0.5).map(|((room, _), c)| room - sphere::arc_dist(c.dir, at, planet.radius)).fold(0.0, f32::max);
        let clear = (0..).map(|i| sphere::offset_dir(Vec3::Y, Quat::from_rotation_y(i as f32 * 2.4) * Vec3::X, 24.0 + i as f32, planet.radius)).find(|d| over(*d) <= 0.0);
        let mut at = clear.unwrap_or(Vec3::X);
        let mut way = sphere::tangent_frame(at).0;
        for _ in 0..60 {
            (at, way) = stepped(at, way, veer(at, way, planet.radius, &rocks), STRIDE, planet.radius);
            hung += u32::from(over(at) > 1.5);
        }
    }
    if hung > 6 {
        return Err(format!("something hangs over him after {hung} of 180 steps: nobody would see him go"));
    }
    Ok(())
}

/// HOST: whoever stands between him and one of us takes a few steps back, one after the other, and does
/// not take his eyes off him. All day somebody has been in the way; now nobody is.
///
/// (The little satellites have a will of their own and never heard of any of this: each of them is
/// held where it hangs, instead of coming down with stars before its eyes.)
#[allow(clippy::type_complexity)]
pub fn make_way(
    time: Res<Time>,
    hush: Res<Hush>,
    planet: Res<CurrentPlanet>,
    him: Query<(&Boss, &Enemy)>,
    men: Query<&Player>,
    mut q: Query<
        (Entity, &mut Enemy, &mut Transform, Option<&mut crate::neighbours::wisp::Orbiter>),
        (Without<Boss>, Without<Part>, Without<Buried>, Without<crate::interact::Pot>),
    >,
    (mut since, mut hangs): (Local<f32>, Local<bevy::platform::collections::HashMap<Entity, Vec3>>),
) {
    if !hush.0 {
        (*since, _) = (0.0, hangs.clear());
        return;
    }
    *since += time.delta_secs();
    let sits = him.iter().find(|(b, _)| b.is_done()).map(|(_, e)| e.dir);
    let men: Vec<Vec3> = men.iter().map(|p| p.dir).collect();
    for (id, mut e, mut tf, wisp) in &mut q {
        let flits = wisp.is_some();
        if let Some(mut o) = wisp {
            (e.slow, e.dir) = (1.0, *hangs.entry(id).or_insert(e.dir));
            (o.vel, o.aim, o.held, o.cd) = (Vec3::ZERO, 0.0, 0.0, o.cd.max(1.5));
        }
        let Some(he) = sits.filter(|_| *since > 0.3 + e.wobble.fract().abs() * 0.6) else { continue };
        let (to, step) = gives_way(e.dir, Held::of(&e), he, &men, planet.radius, time.delta_secs());
        if step <= 0.0 {
            continue;
        }
        // (nobody but this moves him or his picture now)
        let high = tf.translation.length() - planet.surface_point(e.dir).length();
        tf.translation = planet.surface_point(to) + to * high;
        e.stride = (e.stride + step * crate::horde::STRIDE_RATE) % std::f32::consts::TAU;
        e.dir = to;
        if flits {
            hangs.insert(id, to);
        }
    }
}

/// Every machine: whoever is in the light of his screen looks at it, and whoever stands round the
/// telephone looks at that. At the end, whoever is left on the planet has turned round to him; and
/// when he goes up, they look up after him. (Off how they stood when it began, for a joiner's horde
/// is stood up anew every frame.)
#[allow(clippy::type_complexity)]
pub fn everybody_looks(
    time: Res<Time>,
    hush: Res<Hush>,
    him: Query<(&Boss, &Transform, &Fight)>,
    mut q: Query<(Entity, &Enemy, &mut Transform), (Without<Boss>, Without<Part>, Without<crate::interact::Pot>)>,
    planet: Option<Res<CurrentPlanet>>,
    mut was: Local<bevy::platform::collections::HashMap<Entity, Quat>>,
    // (how far round each of them has come, and to what)
    mut watch: Local<bevy::platform::collections::HashMap<Entity, (f32, Vec3)>>,
    (mut since, mut last): (Local<f32>, Local<Vec3>),
) {
    let his = him.iter().find(|(b, ..)| b.kind == HollowCosmonaut);
    if let Some((_, tf, _)) = his {
        *last = tf.translation;
    }
    // (nobody can throw his head back further than that)
    let looking = |tf: &Transform, dir: Vec3, at: Vec3| {
        let to = at - tf.translation;
        let flat = to - dir * to.dot(dir);
        let up = to.dot(dir).atan2(flat.length()).clamp(0.0, 0.75);
        (to.length(), sphere::frame_quat(dir, flat.normalize_or(dir.any_orthonormal_vector())) * Quat::from_rotation_x(up * 0.8))
    };
    if !hush.0 {
        if *since > 0.0 {
            was.clear();
            *since = 0.0;
        }
        // while he walks it is only those his light has found; and then they come to themselves
        // again, and look about for whoever it was they were after
        let up = |tf: &Transform| tf.translation.normalize_or(Vec3::Y);
        let on: Vec<(Shape, Vec3)> = him
            .iter()
            .filter_map(|(b, tf, f)| Some((spell(b.kind, f, up(tf))?, tf.translation + up(tf) * if b.kind == HollowCosmonaut { 4.5 } else { 0.8 })))
            .collect();
        let Some(planet) = planet.filter(|_| !(on.is_empty() && watch.is_empty())) else { return };
        let dt = time.delta_secs();
        watch.retain(|id, _| q.contains(*id));
        for (id, e, mut tf) in &mut q {
            let sees = on.iter().find(|(spell, _)| gapes(spell, e, &planet)).map(|(_, at)| *at);
            let had = watch.get(&id).copied();
            let Some(at) = sees.or(had.map(|(_, at)| at)) else { continue };
            let k = (had.map_or(0.0, |(k, _)| k) + if sees.is_some() { dt / 0.5 } else { -dt / 0.4 }).clamp(0.0, 1.0);
            if k <= 0.0 {
                watch.remove(&id);
                continue;
            }
            watch.insert(id, (k, at));
            let (_, want) = looking(&tf, e.dir, at);
            tf.rotation = tf.rotation.slerp(want, k * k * (3.0 - 2.0 * k));
        }
        return;
    }
    watch.clear();
    *since += time.delta_secs();
    for (id, e, mut tf) in &mut q {
        let start = *was.entry(id).or_insert(tf.rotation);
        let (far, want) = looking(&tf, e.dir, *last);
        // one after another, whoever is nearest first
        let k = ((*since - 0.6 - far * 0.035 - e.wobble.fract().abs() * 0.7) / 1.1).clamp(0.0, 1.0);
        tf.rotation = start.slerp(want, k * k * (3.0 - 2.0 * k));
    }
}

/// Every machine with a picture, for its own man (who is turned for everybody else by the wire): and so
/// does Milo, for as long as nobody sends him anywhere. He turns to him where he stands, and puts his
/// head back for it; and when the other one goes up he looks after him. (As he looks up when the sky
/// does something: `events::gaze::he_looks_too`.)
#[allow(clippy::type_complexity)]
pub fn he_looks(
    time: Res<Time>,
    hush: Res<Hush>,
    him: Query<(&Boss, &Transform)>,
    mut me: Query<(&Milo, &mut Player, &PlayerState, &crate::player::InputIntent, &GlobalTransform), With<crate::player::LocalPlayer>>,
    mut heads: Query<&mut Transform, (With<MiloPart>, Without<Milo>, Without<Boss>)>,
    (mut at, mut back): (Local<Vec3>, Local<f32>),
) {
    if let Some((_, tf)) = him.iter().find(|(b, _)| b.is_done()) {
        *at = tf.translation + tf.translation.normalize_or(Vec3::Y) * 4.2;
    }
    let ease = 1.0 - (-3.0 * time.delta_secs()).exp();
    for (milo, mut p, ps, intent, tf) in &mut me {
        let stands = hush.0 && !ps.dead && intent.wish == Vec3::ZERO && p.vel_t.length() < 0.5 && p.grounded;
        let to = *at - (tf.translation() + p.dir * 0.6);
        let (high, way) = (to.dot(p.dir), flat(to, p.dir));
        if stands && way != Vec3::ZERO {
            p.facing = way;
        }
        let want = if stands { high.atan2((to - p.dir * high).length()).clamp(0.0, 0.85) } else { 0.0 };
        *back += (want - *back) * ease;
        if let (Ok(mut head), true) = (heads.get_mut(milo.head()), *back > 0.01) {
            head.rotation *= Quat::from_rotation_x(*back);
        }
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

/// Which foot is in the air, or came down last: 1 his right, -1 his left. (He counts them, in the first
/// fight, and what is left over is how far this one takes him round: `veers`.)
pub fn foot(f: &Fight) -> f32 {
    if f.extra.round() as i32 % 2 == 0 { 1.0 } else { -1.0 }
}

/// How far to the left this step takes him, in radians.
pub fn veers(f: &Fight) -> f32 {
    f.extra - f.extra.round()
}

/// How far this step takes him: the first after he has stood still is only half of one.
pub fn advance(f: &Fight) -> f32 {
    if f.at == 0 || f.at == 7 { STRIDE * 0.5 } else { STRIDE }
}

/// Where the boot that is in the air comes down: half a step ahead of where he will be.
fn footfall(f: &Fight, dir: Vec3, radius: f32) -> Vec3 {
    let (on, ahead) = stepped(dir, f.way, veers(f), advance(f), radius);
    let (on, ahead) = walked(on, ahead, STRIDE * 0.5, radius);
    sphere::offset_dir(on, ahead.cross(on), HIP * foot(f), radius)
}

/// So many metres on, and round by `turn` meanwhile.
fn stepped(dir: Vec3, way: Vec3, turn: f32, metres: f32, radius: f32) -> (Vec3, Vec3) {
    let (on, ahead) = walked(dir, Quat::from_axis_angle(dir, turn * 0.5) * way, metres, radius);
    (on, Quat::from_axis_angle(on, turn * 0.5) * ahead)
}

/// How far he comes round in one step, at the most, and how many steps ahead he looks where he is going.
const VEERS: f32 = 0.14;
const SEES: usize = 10;

/// How much room he leaves something, from the middle of it to the middle of him, and how much he minds. A hat
/// reaches out about three quarters as far as its stem is high, and none is to hang over him wherever he
/// stops: he is to be seen, and all the way up. What is no higher than his shin he only does not
/// tread on, if there is as good a way beside it.
pub fn room(c: &PropCollider) -> (f32, f32) {
    if c.height > 2.9 { (1.6 + c.radius.max(0.72 * c.height), 1.0) } else { (2.0 + c.radius, 0.08) }
}

/// He has walked round it so often that he knows where everything stands. He does not look: he goes a
/// little to one side of it, in good time, and then straight on.
pub fn veer(dir: Vec3, way: Vec3, radius: f32, rocks: &[PropCollider]) -> f32 {
    let sight = ((SEES as f32 * STRIDE + 10.0) / radius).cos();
    let about: Vec<(Vec3, f32, f32)> = rocks.iter().filter(|c| c.dir.dot(dir) > sight).map(|c| (c.dir, room(c).0, room(c).1)).collect();
    let toll = |turn: f32, steps: usize| {
        let (mut at, mut on) = (dir, way);
        // (he goes straight on unless there is something)
        let mut toll = turn.abs() * 0.2 * steps as f32;
        for i in 0..SEES {
            (at, on) = stepped(at, on, if i < steps { turn } else { 0.0 }, STRIDE, radius);
            let near = about.iter().map(|(c, room, minds)| minds * (room - sphere::arc_dist(*c, at, radius)).max(0.0).powi(2)).sum::<f32>();
            toll += near * (1.0 - 0.06 * i as f32);
        }
        toll
    };
    let ways = (-4..=4).flat_map(|i| [2, 5, 9].map(|steps| (i as f32 * VEERS / 4.0, steps)));
    ways.min_by(|a, b| toll(a.0, a.1).total_cmp(&toll(b.0, b.1))).map_or(0.0, |w| w.0)
}

pub(super) fn begin(me: &mut Me, w: &mut Arena) {
    let here = me.e.dir;
    let radius = w.planet.radius;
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
                    w.commands.entity(me.id).try_insert(Grip { to_come: many, many, next: 2.4, loose: 2.0, ..default() });
                }
                2 => {
                    w.commands.entity(me.id).try_remove::<Grip>();
                }
                _ => {
                    // there is somebody. He turns round to him, before he sits down
                    me.f.extra = still_to_go(me, w).clamp(-TURNS, TURNS);
                }
            }
        }
        (Step::Warn, Does::Walk) => {
            let round = veer(here, me.f.way, radius, w.ground().rocks) * advance(me.f) / STRIDE;
            me.f.extra = (me.f.extra.round() + 1.0) % 64.0 + round;
            me.f.aim = footfall(me.f, here, radius);
        }
        // (but for the time when he is not alone with it: then it is they who are taken off him)
        (Step::Strike, Does::Listen | Does::Call) if me.f.phase != 1 => {
            let tired = me.e.max_hp * TIRES * me.f.clock;
            me.e.hp = (me.e.hp - tired).max(me.e.max_hp * PHASES[me.f.phase as usize].until);
        }
        _ => {}
    }
}

/// How far he can turn round to somebody (his head does the rest), and how far he has got with it.
const TURNS: f32 = 2.6;
fn turned_by(t: f32) -> f32 {
    let k = ((t - 0.7) / 2.0).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}
pub fn round_to(f: &Fight, t: f32) -> f32 {
    f.extra * turned_by(t)
}

/// From the way he faces to whoever is nearest.
fn still_to_go(me: &Me, w: &Arena) -> f32 {
    let to = w.nearest(me.e.dir).map_or(me.f.way, |s| me.toward(s.dir));
    me.f.way.cross(to).dot(me.e.dir).atan2(me.f.way.dot(to))
}

pub(super) fn tick(me: &mut Me, w: &mut Arena) {
    match (me.f.step, me.f.does(me.kind)) {
        (Step::Enter, _) if me.f.phase == 3 => {
            // (who may have walked on meanwhile: for as long as it is young, the turn goes with him)
            if me.f.t < 2.0 {
                let all = (still_to_go(me, w) / (1.0 - turned_by(me.f.t))).clamp(-TURNS, TURNS);
                me.f.extra += (all - me.f.extra).clamp(-2.4 * me.dt, 2.4 * me.dt);
            }
            let on = round_to(me.f, me.f.t) - round_to(me.f, me.f.t - me.dt);
            me.f.way = Quat::from_axis_angle(me.e.dir, on) * me.f.way;
        }
        // he comes over the horizon walking, and has never stopped but to listen
        (Step::Warn, Does::Walk) => {
            let pace = advance(me.f) / STEP;
            me.f.way = Quat::from_axis_angle(me.e.dir, veers(me.f) / STEP * me.dt) * me.f.way;
            me.go(&w.planet, pace);
        }
        // (the other boot comes up beside the one that is down)
        (Step::Strike, Does::Listen) | (Step::Warn, Does::Call) if me.f.phase == 0 && me.f.t < CLOSES => me.go(&w.planet, STRIDE * 0.5 / CLOSES),
        (Step::Enter | Step::Strike | Step::Warn | Step::Rest, Does::Nobody | Does::Call) if me.f.phase == 1 => nobody(me, w),
        // he has gone up. There is nobody to have been beaten, but the way home is open. (Not
        // before every machine has seen that he is there: `rig::into_the_ring`)
        (Step::Rest, Does::Leave) if !w.run.boss_dead && me.f.t > 0.6 => {
            w.run.boss_dead = true;
            w.run.boss_kills += 1;
            w.gone_home(me.id, me.f.mark);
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
            commands.entity(id).try_remove::<(Clings, crate::bestiary::SelfSteered)>();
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

pub(super) fn track(f: &Fight, planet: &CurrentPlanet) -> (Option<Vec3>, f32) {
    match (f.does(HollowCosmonaut), since_answered(f)) {
        (Does::Leave, Some(t)) => {
            let (dir, high) = goes(f, t, planet.radius);
            (Some(dir), high)
        }
        _ => (None, 0.0),
    }
}

/// How far up the ring is, and how far round the world from where he sat he comes to it: in
/// radii of the world.
const HOME: (f32, f32) = (0.96, 0.55);

/// He lets go of the ground: slowly, then as if he had never been heavy. Up, and backwards away
/// from whoever answered him, who can see his face the whole way; until he is a man no bigger
/// than a thumb, with a light on his shoulder, among all the others up there.
fn goes(f: &Fight, t: f32, radius: f32) -> (Vec3, f32) {
    let k = ((t - LIFTS) / (LEAVES - LIFTS)).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let away = -toward(f.mark, f.aim).unwrap_or(f.way);
    (sphere::offset_dir(f.mark, away, HOME.1 * radius * k.powf(1.6), radius), HOME.0 * radius * k)
}

/// He sits the way he was walking. Once he is off the ground, he comes round to whoever it was.
pub(super) fn facing(f: &Fight, up: Vec3) -> Quat {
    let way = match since_answered(f) {
        Some(t) if f.does(HollowCosmonaut) == Does::Leave => {
            let k = ((t - LIFTS - 0.4) / 5.0).clamp(0.0, 1.0);
            let to = toward(f.mark, f.aim).unwrap_or(f.way);
            let off = f.way.cross(to).dot(f.mark).atan2(f.way.dot(to));
            Quat::from_axis_angle(f.mark, off * k * k * (3.0 - 2.0 * k)) * f.way
        }
        _ => f.way,
    };
    sphere::frame_quat(up, way)
}
/// While he waits: when that telephone rings for the first time, and how often. (`noise` says it to the
/// ears, and `paint` to somebody on the other side of the world.)
pub const RINGS: (f32, f32) = (1.2, 5.2);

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
        // (it is a good deal to ask of somebody: whoever stands there gets something for it)
        0 => (g.light, g.take) = (screen(f, e.dir), IN_THE_LIGHT),
        // there is nothing in there to hit. There is only what is holding on to it
        1 | 3 => g.take = 0.0,
        _ => {}
    }
}

/// Whatever he pulls down on himself comes down on him: so much of him for every body of it, and so
/// much a beat at the most.
const COMES_DOWN: (f32, f32) = (0.002, 0.02);

/// The fourth beat is over, and there they are, all of them at once. It is they who end this, with
/// whatever you have in your hand by then; whoever has a poor one has only to see to it that he does
/// not go with them.
pub(super) fn comes_down_on_him(e: &mut Enemy, many: u32) {
    if many == 0 {
        return;
    }
    e.hp = (e.hp - e.max_hp * (many as f32 * COMES_DOWN.0).min(COMES_DOWN.1)).max(e.max_hp * PHASES[2].until);
    e.flash = 1.0;
}

/// Is this the beat the ground lets go on, and how hard does it slide?
pub fn slides(f: &Fight) -> f32 {
    if !f.is(HollowCosmonaut, Does::Fall, Step::Strike) || f.t > PULL.1 {
        return 0.0;
    }
    let k = f.t / PULL.1;
    PULL.0 * (k / 0.12).min(1.0) * ((1.0 - k) / 0.25).min(1.0)
}

/// How hard his heart beat within these last `dt` seconds: three times that climb, and on the fourth the
/// ground lets go. `noise` says it to the ears, `paint` to the eyes, `rumble` to the hands.
pub fn beat(kind: BossKind, f: &Fight, dt: f32) -> f32 {
    let (n, since) = match f.step {
        _ if kind != HollowCosmonaut || f.does(kind) != Does::Fall => return 0.0,
        Step::Warn if f.t < BEAT * 3.0 => ((f.t / BEAT).floor(), f.t % BEAT),
        Step::Strike => (3.0, f.t),
        _ => return 0.0,
    };
    if since < dt { 0.4 + 0.2 * n } else { 0.0 }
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
            if e.hover < 0.5 && far < PULL.2 {
                e.dir = sphere::step_toward(e.dir, him.dir, (speed * SPILLS * dt).min((far - 1.2).max(0.0)) / planet.radius);
                // (nobody bites anybody on his way down a drain)
                e.contact_cd = e.contact_cd.max(0.35);
            }
        }
    }
}
