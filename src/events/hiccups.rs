//! HICCUPS: the planet has them. Six of them, on the first six notes of the tune, and whoever is
//! standing when it goes is thrown four metres up: him, them, and the lids of the chests. Whoever was
//! in the air already is not. And whatever he hits while it hangs up there, kicking, he hits twice as
//! hard, and it leaves for good. (docs/ACT_THREE.md §5)
//!
//! A hiccup cannot be painted on the ground, for it is the ground. What says that one is coming is a
//! ring of dust that runs together under his boots, seven tenths of a second long: it arrives, and up
//! they go. It keeps the beat, so after two of them nobody looks at it any more.
//!
//! All of it hangs on the age of the event and on nothing else. So every machine has the same hiccup
//! on the same note without a word on the wire: each throws the bodies it moves itself, and draws
//! everybody else's in the air.

use super::{level, Beats, Event, EventKind, On};
use crate::bits::Bits;
use crate::content::planets::PlanetKind;
use crate::enemies::{Boss, Buried, Enemy, Stunned};
use crate::fx::{self, Shake};
use crate::interact::Pot;
use crate::messages::{HitMsg, Sfx, SfxAt};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player};
use crate::run::PlayerState;
use crate::techs::MoveTech;
use bevy::prelude::*;
use std::collections::HashMap;

/// The seconds of the event at which it goes, and what it sings (semitones over middle C): one on
/// every beat of a tune that is taking its time.
pub const AT: [f32; 6] = [3.2, 5.3, 7.4, 9.5, 11.6, 13.7];
const TUNE: [f32; 6] = [7.0, 16.0, 14.0, 12.0, 14.0, 12.0];
/// How long before each of them the dust begins to run.
pub const TOLD: f32 = 0.7;
/// How high they go (m). What is big and heavy goes this share of it.
pub const UP: f32 = 4.0;
const HEAVY: f32 = 0.55;
/// What a blow is worth to somebody up there.
const TWICE: f32 = 2.0;
/// The dust: from how far it comes (m), and how many puffs of it.
const FROM: f32 = 8.5;
const PUFFS: usize = 26;
/// Feet that a puff is drawn under, at most, and how near to him they have to be (m).
const FEET: (usize, f32) = (60, 34.0);

pub fn register(app: &mut App) {
    use crate::net::{is_client, is_simulating};
    app.init_resource::<Tally>().add_systems(
        Update,
        (
            throw_him.after(super::tick).before(crate::player::player_physics),
            // (nobody can bite while his feet are off the ground)
            kick.after(super::conduct).before(crate::enemies::enemy_move).run_if(is_simulating),
            twice.before(crate::combat::apply_hits).run_if(is_simulating),
            twice.before(crate::combat::foresee_hits).run_if(is_client),
            // (as the bloom's wave does: after everybody who moves the crowd, before anybody looks at it)
            lift_them
                .after(crate::enemies::enemy_move)
                .after(crate::bestiary::skimmer_update)
                .after(crate::netenemy::drive_proxies)
                .before(crate::horde::act),
        )
            .run_if(in_state(crate::AppState::InRun).and(crate::world_live)),
    );
}

pub fn register_looks(app: &mut App) {
    app.add_systems(
        Update,
        show.after(super::tick).run_if(in_state(crate::AppState::InRun).and(crate::world_live).and(resource_exists::<CurrentPlanet>)),
    );
}

/// What came of it, for the staged test: how many went up at each of them, and blows that counted twice.
#[derive(Resource, Default, Debug, Clone)]
pub struct Tally {
    pub went: [u32; 6],
    pub twice: u32,
}

fn gravity() -> f32 {
    PlanetKind::Pebble.def().gait.gravity
}

/// How fast it throws somebody who is to come `up` metres high.
fn kicks(up: f32) -> f32 {
    (2.0 * gravity() * up).sqrt()
}

/// How long he is off the ground.
fn aloft_for(up: f32) -> f32 {
    2.0 * kicks(up) / gravity()
}

/// How high this one goes.
fn reach(e: &Enemy) -> f32 {
    UP * if e.scale > 1.35 { HEAVY } else { 1.0 }
}

/// Seconds since the last one went, if one has.
fn since(on: &On) -> Option<f32> {
    AT.iter().rev().find(|at| on.age >= **at).map(|at| on.age - at)
}

/// How high over the ground one of the crowd is just now, and how far through his flight (0..1), if
/// the last hiccup has him up there. (Whoever flies anyway was never standing.)
pub fn flight(on: &On, e: &Enemy) -> Option<(f32, f32)> {
    let s = since(on).filter(|_| e.hover <= 0.0)?;
    let up = reach(e);
    let k = s / aloft_for(up);
    (k < 1.0).then(|| (up * 4.0 * k * (1.0 - k), k))
}

/// How far the band puts its instruments down (`Event::still`): six notes of a tune, two seconds apart, want to
/// be heard. It picks them up again when the last of them is on their feet.
pub fn still(age: f32) -> f32 {
    let (from, to) = (AT[0] - TOLD - 0.6, AT[5] + aloft_for(UP));
    0.92 * ((age - from) / 0.6).clamp(0.0, 1.0) * (1.0 - (age - to) / 0.8).clamp(0.0, 1.0)
}

/// Every machine, for the bodies it moves. (Not off a rail nor off the roof of a train, and not while he
/// lies on his shell: that would be taking something away.)
fn throw_him(event: Res<Event>, mut beats: Local<Beats>, mut q: Query<(&mut Player, &MoveTech, &PlayerState)>) {
    let Some(on) = event.on(EventKind::Hiccups) else { return };
    beats.look(on);
    if !AT.iter().any(|at| beats.passed(*at)) {
        return;
    }
    for (mut p, tech, ps) in &mut q {
        if ps.dead || !p.grounded || tech.grind.is_some() || tech.train.on || p.slide_timer > 0.0 {
            continue;
        }
        toss(&mut p, UP);
    }
}

/// Up he goes. (His legs are his own up there: he may jump again, and see the whole of it.)
pub fn toss(p: &mut Player, up: f32) {
    p.vel_r = p.vel_r.max(kicks(up));
    p.height = p.height.max(0.05);
    p.grounded = false;
    p.rising = false;
    p.jumps_used = 0;
}

/// HOST: whoever was standing has lost the ground for a moment, and with it whatever he was about to
/// do. (The way a Whoopee has them: they know how to be it, and it is known on every machine.)
#[allow(clippy::type_complexity)]
fn kick(
    mut commands: Commands,
    event: Res<Event>,
    mut beats: Local<Beats>,
    mut tally: ResMut<Tally>,
    mut q: Query<(Entity, &Enemy, Option<&mut Stunned>), (Without<Boss>, Without<crate::bosses::Part>, Without<Buried>, Without<Pot>)>,
) {
    let Some(on) = event.on(EventKind::Hiccups) else { return };
    beats.look(on);
    let Some(i) = AT.iter().position(|at| beats.passed(*at)) else { return };
    for (id, e, stunned) in &mut q {
        if e.hover > 0.0 {
            continue;
        }
        let secs = aloft_for(reach(e));
        tally.went[i] += 1;
        match stunned {
            Some(mut s) => s.secs = s.secs.max(secs),
            None => {
                commands.entity(id).try_insert(Stunned { secs });
            }
        }
    }
}

/// Every machine that settles a blow, or foresees one: it lands twice on somebody who has nothing to
/// hold on to.
#[allow(clippy::type_complexity)]
fn twice(
    event: Res<Event>,
    mut hits: MessageMutator<HitMsg>,
    crowd: Query<&Enemy, (Without<Boss>, Without<crate::bosses::Part>, Without<Buried>, Without<Pot>)>,
    mut tally: ResMut<Tally>,
) {
    let Some(on) = event.on(EventKind::Hiccups) else {
        hits.clear();
        return;
    };
    for hit in hits.read() {
        if crowd.get(hit.target).is_ok_and(|e| flight(on, e).is_some()) {
            hit.amount *= TWICE;
            hit.crit = true;
            tally.twice += 1;
        }
    }
}

/// Every machine: how they hang there. (It is their picture that flies; the horde's own rules have
/// them standing where they stood.)
#[allow(clippy::type_complexity)]
fn lift_them(
    event: Res<Event>,
    // (as it was, and as it was put: somebody who steers himself does not stand up again by himself
    // every frame, and would go higher and higher)
    mut put: Local<HashMap<Entity, (Transform, Transform)>>,
    mut q: Query<(Entity, &Enemy, &mut Transform), (Without<Boss>, Without<crate::bosses::Part>, Without<crate::bosses::Clings>, Without<Buried>, Without<Pot>)>,
) {
    if !put.is_empty() {
        for (id, _, mut tf) in &mut q {
            if let Some((was, _)) = put.remove(&id).filter(|p| p.1 == *tf) {
                *tf = was;
            }
        }
        put.clear();
    }
    let Some(on) = event.on(EventKind::Hiccups) else { return };
    for (id, e, mut tf) in &mut q {
        let Some((up, k)) = flight(on, e) else { continue };
        let was = *tf;
        // each of them goes over in his own way, and all of them come down on their feet
        let dice = (id.index_u32().wrapping_mul(0x9E37_79B9) >> 16) as f32 / 65_535.0 - 0.5;
        let over = (k * std::f32::consts::PI).sin();
        tf.translation += e.dir * up;
        tf.rotation = Quat::from_axis_angle(e.dir, dice * 2.2 * over) * tf.rotation * Quat::from_rotation_x(-0.5 * over + dice * over);
        put.insert(id, (was, *tf));
    }
}

/// For the lids of the chests (`scenery::dress`): it goes now.
pub fn pops(event: &Event, beats: &mut Beats) -> bool {
    let Some(on) = event.on(EventKind::Hiccups) else { return false };
    beats.look(on);
    AT.iter().any(|at| beats.passed(*at))
}

/// What there is to see and to hear of it.
#[allow(clippy::type_complexity)]
fn show(
    mut commands: Commands,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    mut beats: Local<Beats>,
    mut shake: ResMut<Shake>,
    me: Query<&Player, With<LocalPlayer>>,
    crowd: Query<&Enemy, (Without<Boss>, Without<Buried>, Without<Pot>)>,
    mut out: MessageWriter<SfxAt>,
) {
    let Some(on) = event.on(EventKind::Hiccups) else { return };
    beats.look(on);
    let Some(me) = me.iter().next() else { return };
    let (r, up) = (planet.radius, me.dir);
    let ground = planet.surface_point(up);
    // it runs together where he will be standing by then
    if AT.iter().any(|at| beats.passed(at - TOLD)) {
        let ahead = crate::sphere::advance(up, me.vel_t * TOLD * 0.9, r, 1.0).0;
        let (x, z) = crate::sphere::tangent_frame(ahead);
        let heart = planet.surface_point(ahead) + ahead * 0.35;
        let ring: Vec<(Vec3, Vec3)> = (0..PUFFS)
            .map(|i| {
                let a = i as f32 / PUFFS as f32 * std::f32::consts::TAU;
                let out = x * a.cos() + z * a.sin();
                let d = crate::sphere::offset_dir(ahead, out, FROM, r);
                (planet.surface_point(d) + d * 0.30, d)
            })
            .collect();
        fx::draw(&mut commands, move |b: &mut Bits| {
            use crate::bits::{Bit, Shape};
            let col = b.dust;
            for (i, (at, d)) in ring.iter().enumerate() {
                // (a straight line would take it through the glass: it hops there)
                const FALL: f32 = 12.0;
                let vel = (heart - *at) / TOLD + *d * FALL * TOLD * 0.5;
                b.add(Bit::new(Shape::Puff, *at, *d, 0.55 + 0.25 * (i % 3) as f32, TOLD * 1.08, col).vel(vel).falls(FALL).to(bits_cream(col)));
            }
        });
        shake.add(0.05);
    }
    let Some(i) = AT.iter().position(|at| beats.passed(*at)) else { return };
    let here = ground + up * 1.2;
    out.write(SfxAt::new(Sfx::Hic, here));
    out.write(SfxAt { pitch: TUNE[i], ..SfxAt::new(Sfx::Plink, here) });
    shake.add(0.34);
    // (every foot that leaves the ground leaves something behind, the nearest first)
    let mut feet: Vec<(f32, Vec3, f32)> = crowd
        .iter()
        .filter(|e| e.hover <= 0.0)
        .map(|e| (crate::sphere::arc_dist(e.dir, up, r), e.dir, e.scale))
        .filter(|f| f.0 < FEET.1)
        .collect();
    feet.sort_by(|a, b| a.0.total_cmp(&b.0));
    feet.truncate(FEET.0);
    let feet: Vec<(Vec3, Vec3, f32)> = feet.into_iter().map(|(_, d, s)| (planet.surface_point(d) + d * 0.1, d, s)).collect();
    let way = level(me.vel_t, up);
    fx::draw(&mut commands, move |b: &mut Bits| {
        b.dust(ground + up * 0.1, up, way, 16, 4.2, 0.62);
        for (at, d, s) in &feet {
            b.dust(*at, *d, Vec3::ZERO, 3, 1.6, 0.34 * s);
        }
    });
}

fn bits_cream(col: Vec3) -> Vec3 {
    col.lerp(crate::bits::CREAM, 0.6)
}

// ─── self-check ─────────────────────────────────────────────────────────────

/// Each has its warning whole, nobody is still in the air at the next one, and they are all down
/// before it is over. And nobody is thrown so high that he loses the place.
pub fn self_check() -> Result<(), String> {
    let row = EventKind::Hiccups.row();
    let air = aloft_for(UP);
    if AT[0] - TOLD < row.warn || AT[5] + air > row.secs - row.out {
        return Err(format!("hiccups: the first is seen {:.1} s in, the last is over at {:.1} s", AT[0] - TOLD, AT[5] + air));
    }
    for w in AT.windows(2) {
        // (and it is a tune: one on every beat)
        if w[1] - w[0] < air + 0.3 || ((w[1] - w[0]) - (AT[1] - AT[0])).abs() > 1e-3 {
            return Err(format!("hiccups: {:.2} s between two of them, and {air:.2} s in the air", w[1] - w[0]));
        }
    }
    if AT.iter().any(|at| still(*at) < 0.9) || still(0.0) > 0.0 || still(row.secs) > 0.0 {
        return Err("hiccups: the band plays over them, or never again".into());
    }
    let on = |age: f32| On { kind: EventKind::Hiccups, age, seed: 1, at: Vec3::Y, north: Vec3::X, cue: None };
    let mut top = 0.0f32;
    let e = Enemy {
        kind: crate::content::enemies::EnemyKind::Shambler,
        dir: Vec3::Y,
        hover: 0.0,
        speed: 0.0,
        damage: 0.0,
        xp: 0.0,
        hp: 1.0,
        max_hp: 1.0,
        elite: false,
        contact_cd: 0.0,
        slow: 0.0,
        knock: Vec3::ZERO,
        flash: 0.0,
        scale: 1.0,
        wobble: 0.0,
        stride: 0.0,
    };
    for i in 0..1800 {
        let age = i as f32 * 0.01;
        let up = flight(&on(age), &e).map_or(0.0, |f| f.0);
        top = top.max(up);
        if up > 0.0 && AT.iter().all(|at| age < *at || age > at + air + 0.02) {
            return Err(format!("hiccups: somebody hangs in the air at {age:.2} s"));
        }
    }
    if (top - UP).abs() > 0.02 {
        return Err(format!("hiccups: they go {top:.2} m up"));
    }
    Ok(())
}
