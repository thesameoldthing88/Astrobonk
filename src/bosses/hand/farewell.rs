//! The last of THE HAND. It has let go of the world, and nobody is fighting any more: the horde stands and
//! looks (`cosmonaut::hush`), and what is printed on his helmet is out of the way.
//!
//! | seconds | |
//! |---|---|
//! | [`GONE`] | his thumb is off the sky: the light falls in, all of it |
//! | [`RISES`] | and all round the horizon five fingers come up: the world lies on an open palm |
//! | [`STILL`] | which holds very still. It has no eyes, but it is looking |
//! | [`SINKS`] | it takes itself out from under him, and there is a sky with nothing in it |
//! | [`COMES`] | then it comes up over the horizon he is looking at, all of it: as big as a glove |
//! | [`WAVES`] | and waves |
//! | [`BACKS`] | and goes, over on its back, so that one can see up its sleeve. There is a label |
//! | [`LASTS`] | up there it goes on waving. (`rig::into_the_ring`) |
//!
//! It takes the stick away from nobody. Whoever feels like it can wave back (`[use]`), on whichever machine
//! he sits, and then it is glad.

use super::*;
use crate::interact::Thing;
use crate::orbit::Guest;

const GONE: f32 = 0.55;
const RISES: (f32, f32) = (0.55, 2.7);
const STILL: f32 = 6.4;
const SINKS: (f32, f32) = (STILL, 8.7);
/// (Where he is by then, and where he looks, is settled here: nobody sees any of it.)
const PLACED: f32 = 8.8;
pub const COMES: (f32, f32) = (9.5, 11.7);
pub const WAVES: f32 = 12.5;
pub const WAVE: f32 = 1.42;
const TIMES: f32 = 3.0;
pub const BACKS: f32 = 17.6;
/// It lies over, stays like that, and rights itself.
const LIES: (f32, f32, f32, f32) = (17.9, 19.4, 21.4, 23.0);
pub const LASTS: f32 = 25.0;

/// Ahead of him, and under the ground he stands on: where its wrist is when it waves.
const FAR: f32 = 62.0;
const LOW: f32 = -23.0;
const SIZE: f32 = 1.05;
/// ...and in the end.
const AWAY: (f32, f32, f32) = (118.0, 34.0, 0.72);

/// To wave back at it, among the things a hand can be laid on: from anywhere it can be seen from.
pub const WAVE_BACK: Thing = Thing(34);
pub const WAVED: u8 = 1 << 5;
/// How long it is glad for, and how long he holds his own hand up.
const GLAD: f32 = 2.6;

/// Seconds since the fist flew open.
pub fn clock(f: &Fight) -> f32 {
    if f.phase == 3 { (f.clock - f.began).max(0.0) } else { 0.0 }
}

/// Is there anybody to wave back at, who has not been waved at yet?
pub fn waves(f: &Fight) -> bool {
    (WAVES..LASTS - 1.5).contains(&clock(f)) && f.out & WAVED == 0 && f.step != Step::Rest
}

/// Mission Control has seen it too (`voice`).
pub fn she_sees(f: &Fight) -> bool {
    (WAVES + 0.7..WAVES + 2.0).contains(&clock(f))
}

/// Who waved back, and how many seconds ago.
pub fn waved(f: &Fight) -> Option<(u8, f32)> {
    (f.phase == 3 && f.out & WAVED != 0).then(|| (f.who, f.clock - f.when))
}

/// HOST: somebody did.
pub fn answer(f: &mut Fight, who: u8) {
    if waves(f) {
        (f.who, f.when) = (who, f.clock);
        f.out |= WAVED;
        f.n = f.n.wrapping_add(1);
    }
}

/// It nods from side to side, a little late in the fingers. (`t` from when it begins to.)
fn wag(t: f32, times: f32) -> f32 {
    if !(0.0..times * WAVE).contains(&t) {
        return 0.0;
    }
    // (it swings out before it swings back: the first and the last are half a wave)
    0.46 * (TAU * t / WAVE).sin() * span(t, 0.0, 0.25) * span(times * WAVE - t, 0.0, 0.25)
}

pub fn pose(f: &Fight, now: f32, radius: f32) -> Pose {
    let c = clock(f);
    if c < GONE {
        let off = ease(c / GONE);
        let open: [f32; 5] = std::array::from_fn(|i| if i == 0 { ease(c / 0.40) } else { 1.0 });
        return pose::fist(f.mark, f.aim, 1.0, open, radius, now).moved(-f.mark * 70.0 * off * off);
    }
    if c < PLACED {
        // it comes up as something does that is held very carefully, and goes as quietly
        let up = (c - RISES.0) / (RISES.1 - RISES.0);
        let low = 46.0 * (1.0 - up.clamp(0.0, 1.0)).powi(3) + 62.0 * ((c - SINKS.0) / (SINKS.1 - SINKS.0)).clamp(0.0, 1.0).powi(2);
        return pose::palm(f.mark, flat(f.aim, f.mark), low, f.spot - f.mark, radius);
    }
    let (up, way) = (f.spot, flat(f.aim, f.spot));
    let comes = (c - COMES.0) / (COMES.1 - COMES.0);
    let mut high = LOW - 50.0 * (1.0 - comes.clamp(0.0, 1.0)).powi(3);
    // (it settles, like somebody who has made up his mind to come)
    high += 1.2 * span(comes, 0.6, 0.9) * (1.0 - span(comes, 0.9, 1.25));
    let mut lean = wag(c - WAVES, TIMES);
    // Somebody waved back! Twice as quick, and off the ground.
    if let Some((_, t)) = waved(f).filter(|(_, t)| *t < GLAD) {
        let k = span(t, 0.0, 0.2) * (1.0 - span(t, GLAD - 0.4, GLAD));
        lean += (0.62 * (TAU * t / 0.80).sin() - lean) * k;
        high += 3.4 * (PI * t / 0.80).sin().abs() * k;
    }
    // Away with it: up, over on its back (it stays as near as it was until that has been read), and off; and up
    // there it waves on.
    let (back, off) = (span(c, BACKS, LASTS), span(c, LIES.2 - 0.9, LASTS));
    let tips = 1.32 * span(c, LIES.0, LIES.1) * (1.0 - span(c, LIES.2, LIES.3));
    let far = FAR + (AWAY.0 - FAR) * off;
    let high = high + (AWAY.1 - LOW) * back;
    let size = SIZE + (AWAY.2 - SIZE) * off;
    let on = c - (LASTS - 2.0 * WAVE);
    let lean = lean + if on > 0.0 { 0.42 * (TAU * on / WAVE).sin() * span(on, 0.0, 0.5) } else { 0.0 };
    pose::upright(up, way, far, high, lean, tips, size, radius)
}

/// Where it stands, for the arrow at the edge of his glass and whoever turns his head: under the middle of
/// the palm.
pub fn stands(f: &Fight) -> Option<Vec3> {
    if clock(f) < PLACED {
        return Some(f.mark);
    }
    (f.spot * WORLD + flat(f.aim, f.spot) * FAR).try_normalize()
}

/// The middle of its palm as it waves: what they all look at.
pub fn looked_at(kind: BossKind, f: &Fight, radius: f32) -> Option<Vec3> {
    if kind != TheHand || f.phase != 3 {
        return None;
    }
    // (while the world lies in it there is nothing to look at but the fingers: the middle one)
    let c = clock(f);
    Some(if c < PLACED { f.mark * (radius + 12.0) + flat(f.aim, f.mark) * 34.0 } else { pose(f, 0.0, radius).at })
}

/// How high all of it is that has to be in the picture, for the lens (`bosses::look_up`): the end of its
/// middle finger as it holds it up.
pub fn top(f: &Fight, radius: f32) -> Option<Vec3> {
    (f.phase == 3 && clock(f) > PLACED).then(|| pose(f, 0.0, radius).tip(2))
}

/// It comes up where nothing stands in front of it: as near as that is to where he looks, and never so far to
/// one side that he would have to look for it.
fn clear(him: Vec3, looks: Vec3, rocks: &[crate::planet::PropCollider], radius: f32) -> Vec3 {
    // (seen from the lens: how much of what is in the way, that way, is higher than its wrist and in front of it)
    let hidden = |way: Vec3| -> f32 {
        let eye = him * (radius + 6.0) - way * 8.0;
        let side = way.cross(him);
        let of = |p: Vec3| {
            let v = p - eye;
            let flat = Vec2::new(v.dot(side), v.dot(way));
            (flat, v.dot(him).atan2(flat.length()))
        };
        rocks
            .iter()
            .map(|c| {
                let (to, high) = of(c.dir * (radius + c.height));
                let far = to.length().max(1.0);
                let over = ((high - WRIST) / (TIPS - WRIST)).clamp(0.0, 1.0);
                let aside = to.x.atan2(to.y).abs() - (c.radius / far).atan();
                over * (1.0 - span(aside, BROAD * 0.55, BROAD)) * if to.y > 1.0 { 1.0 } else { 0.0 }
            })
            .sum()
    };
    let turned = |i: i32| Quat::from_axis_angle(him, i as f32 * 0.07) * looks;
    let ways = (0..=6).flat_map(|i| [i, -i]).map(|i| (hidden(turned(i)) + 0.012 * i.abs() as f32, i));
    ways.min_by(|a, b| a.0.total_cmp(&b.0)).map_or(looks, |(_, i)| turned(i))
}

/// Seen from there, over the level: the bracelet it comes up as far as, and the end of its middle finger; and
/// how far to either side it swings.
const WRIST: f32 = -0.40;
const TIPS: f32 = 0.10;
const BROAD: f32 = 0.20;

/// HOST: where it comes up is where he looks; and when it is gone, it is gone.
pub fn tick(me: &mut Me, w: &mut Arena) {
    let c = clock(me.f);
    if let Some(s) = w.nearest(me.f.mark).filter(|_| c - me.dt < PLACED) {
        // (as long as the world lies on it, it looks at him: `pose::palm` leans that way)
        let off = me.f.spot.angle_between(s.dir);
        me.f.spot = sphere::step_toward(me.f.spot, s.dir, off * (1.0 - (-1.6 * me.dt).exp()));
        if c >= PLACED {
            (me.f.spot, me.f.aim) = (s.dir, clear(s.dir, s.looks, w.ground().rocks, w.planet.radius));
        }
    }
    if me.f.is(TheHand, Does::Farewell, Step::Rest) && !w.run.boss_dead && me.f.t > 0.6 {
        w.run.boss_dead = true;
        w.run.boss_kills += 1;
        w.gone_home(me.id, me.kind, me.e.dir);
    }
}

/// Every machine: whoever waved back has his hand up.
pub fn hands_up(planet: Option<Res<CurrentPlanet>>, q: Query<(&Boss, &Fight)>, mut men: Query<(&mut crate::milo::Milo, &crate::player::PlayerId, &Transform)>) {
    let (Some(planet), Some(f)) = (planet, q.iter().find(|(b, _)| b.kind == TheHand).map(|(_, f)| *f)) else { return };
    let Some((by, t)) = waved(&f).filter(|(_, t)| *t < GLAD) else { return };
    let Some(there) = looked_at(TheHand, &f, planet.radius) else { return };
    for (mut milo, id, tf) in &mut men {
        if id.0 != by {
            continue;
        }
        // (up and to the side it is on, and to and fro)
        let at = tf.translation;
        let up = at.normalize_or(Vec3::Y);
        let to = flat(there - at, up);
        let side = to.cross(up);
        milo.wants = Some(at + up * 2.05 + to * 0.20 - side * (0.55 + 0.26 * (TAU * t / 0.55).sin()));
    }
}

/// What it is made of goes round up there for as long as there is this world, and waves.
#[derive(Component)]
pub struct WavesOn {
    pub pieces: Vec<Entity>,
    /// Which way was up for whoever it waved to.
    pub up: Vec3,
    pub since: f32,
}

/// Every machine: ...and this is how. (`pose` left off between two waves, right here.)
pub fn waves_on(time: Res<Time>, mut q: Query<(&mut WavesOn, &mut Transform), With<Guest>>, mut kids: Query<&mut Transform, (Without<Guest>, Without<WavesOn>)>) {
    for (mut it, mut tf) in &mut q {
        it.since += time.delta_secs();
        let t = it.since;
        // (three times, and then it holds its hand up for a while to see whether anybody did)
        let round = t.rem_euclid(TIMES * WAVE + 3.4);
        let stands = |lean: f32| pose::upright(Vec3::Y, Vec3::NEG_Z, 0.0, 0.0, lean, 0.0, AWAY.2, 0.0);
        let (p, still) = (stands(wag(round, TIMES)), stands(0.0).at);
        // upright, and its palm to the world
        let up = it.up.normalize_or(Vec3::Y);
        let out = tf.translation.reject_from_normalized(up).try_normalize().unwrap_or_else(|| tf.rotation * Vec3::NEG_Z);
        tf.rotation = sphere::frame_quat(up, out);
        tf.scale = Vec3::ONE;
        for (piece, at) in it.pieces.iter().zip(p.pieces()) {
            if let Ok(mut k) = kids.get_mut(*piece) {
                *k = at.with_translation(at.translation - still);
            }
        }
    }
}

pub(super) fn self_check() -> Result<(), String> {
    let mut f = Fight::new(Vec3::Y, Vec3::NEG_Z);
    (f.phase, f.step, f.mark, f.aim, f.spot) = (3, Step::Strike, Vec3::Y, Vec3::NEG_Z, Vec3::Y);
    let all: f32 = PHASES[3].enter + PHASES[3].moves[0].strike;
    if (all - LASTS).abs() > 0.01 {
        return Err(format!("the Hand's farewell is written for {LASTS} s, and lasts {all}"));
    }
    // it never jumps where somebody could see it, and it is over the horizon when it waves
    let r = WORLD;
    let mut was: Option<Pose> = None;
    for i in 0..(LASTS * 60.0) as usize {
        f.clock = i as f32 / 60.0;
        let p = pose(&f, 0.0, r);
        let seen = (0..5).any(|i| p.tip(i).y > -r * 0.5);
        if let Some(q) = was.filter(|_| seen) {
            let gone = p.at.distance(q.at).max(p.tip(2).distance(q.tip(2)));
            if gone > 7.0 {
                return Err(format!("the Hand jumps {gone:.1} m in a frame, {:.2} s into its farewell", f.clock));
            }
        }
        was = Some(p);
    }
    f.clock = WAVES;
    let p = pose(&f, 0.0, r);
    if p.tip(2).y < r + 4.0 || p.at.y > r {
        return Err(format!("the Hand waves with its fingers {:.1} m over his head", p.tip(2).y - r));
    }
    // nothing in the way: right ahead; something in the way: beside it, and not far; a row of them: as well as it goes
    let block = |across: f32, ahead: f32| crate::planet::PropCollider { dir: pose::beside(Vec3::Y, Vec3::NEG_Z, (across, ahead), r), radius: 2.0, height: 7.5 };
    let off = |rocks: &[crate::planet::PropCollider]| clear(Vec3::Y, Vec3::NEG_Z, rocks, r).angle_between(Vec3::NEG_Z).to_degrees();
    let turned = [off(&[]), off(&[block(0.0, -9.0)]), off(&[block(1.0, 9.0)]), off(&[block(-14.0, 8.0), block(0.5, 9.0)])];
    if turned[0] > 0.1 || turned[1] > 0.1 || !(10.0..25.0).contains(&turned[2]) || !(10.0..25.0).contains(&turned[3]) {
        return Err(format!("the Hand comes up so many degrees from where he looks: {turned:?}"));
    }
    if waves(&f) != true || waved(&f).is_some() {
        return Err("nobody can wave back at the Hand".into());
    }
    answer(&mut f, 3);
    if waved(&f).map(|(who, _)| who) != Some(3) || waves(&f) {
        return Err("the Hand does not know who waved back".into());
    }
    Ok(())
}
