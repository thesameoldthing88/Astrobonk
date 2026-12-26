//! TIDEWALKERS: garden gnomes, four metres tall and smiling. They move in the dark, while nobody
//! looks, and never make a sound.
//!
//! It is the one thing here that is meant to frighten, so it plays fair, and everything below is
//! about that:
//! * The first you see of one is its hat, over the edge of the world: it comes up over the horizon
//!   until somebody could see it, and there it stands. One that nobody has ever looked at keeps
//!   `GNOME_SHY` metres off.
//! * "Looked at" is generous: anything your camera could have in the picture with no hill in
//!   between, whether you noticed or not. A lamp in its eyes holds it a while longer, so that you
//!   can turn round and run.
//! * Everything within a few metres of Milo is in his picture (the camera hangs behind him), so it
//!   cannot walk up to him: it comes as far as the edge of the picture and waits there. If nobody
//!   turns round, the ground under his boots, which he is always looking at, says so for
//!   `GNOME_WINDUP`: step out of it, or look behind you. Do neither, and from one picture to the
//!   next it is THERE, bent over you. It shoves and hurts. It never takes the last of anybody.
//! * Where the sun is it cannot go, and one the sun finds is a stone for good: something to stand
//!   behind (`Stones`, on every machine).

use super::*;
use crate::daynight::Sun;
use crate::enemies::{EnemyProjectile, Telegraph};
use crate::events::devils::Aloft;

/// `EnemyVis::state` is what its paint needs to know (`horde.wgsl`, `gnome` and `stoned`): how it
/// stands in the low three bits, how much of it is stone in the next four; and whether its hand is
/// out for somebody, on top. `heading` is the way it faces.
pub const POSE: u8 = 7;
pub const STONE: u8 = 15 << 3;
pub const REACHES: u8 = 0x80;
/// ...and how it can stand: hands folded, its head on one side, a small wave, hands at its sides and
/// leaning, hands to its mouth, and there you are.
const FOLDED: u8 = 0;
const TILTED: u8 = 1;
const WAVES: u8 = 2;
const LEANS: u8 = 3;
const GIGGLES: u8 = 4;
const FOUND_YOU: u8 = 5;

/// The tip of its hat, and its middle, in heights of its scale.
const TIP: f32 = 2.3;
const MIDDLE: f32 = 0.9;
/// How long it has to have been in somebody's picture before it may come near him (seconds).
const MET: f32 = 0.8;

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Gnome {
    pub pose: u8,
    pub face: Vec3,
    /// How long anybody has had it in the picture so far, all told.
    pub seen: f32,
    /// How long the last lamp still holds it.
    pub dazzled: f32,
    /// Metres it has gone since somebody last looked.
    pub gone: f32,
    /// How long it has been standing just out of somebody's picture.
    pub near: f32,
    /// It is about to: in how long, and over which spot.
    pub touch: Option<(f32, Vec3)>,
    pub rest: f32,
    /// How far the day has got with it, and past 1 how long he has been standing there.
    pub stone: f32,
}

/// How far behind him his camera hangs, and how high (`player::CamRig`, give or take the pitch).
const LENS: (f32, f32) = (6.4, 3.6);

/// Has `m` got a point (from the core) in his picture? The picture is a good bit narrower than
/// this on every screen: what it says is nobody has seen it, nobody has. (Right under the lens is
/// out of the picture as well: one that he backed his camera over is not held by it.)
pub fn sees(m: &Mark, at: Vec3, ground: &Ground) -> bool {
    let eye = m.pos + m.dir * LENS.1 - m.gaze * LENS.0;
    let out = at - eye - m.dir * (at - eye).dot(m.dir);
    out.length() > 1.0 && out.angle_between(m.gaze) < GNOME_GAZE && !hidden(eye, at, ground)
}

/// Whether a step from `up` towards `to` does not take it in front of (or into) the camera of `m`.
fn clear_of_the_lens(m: &Mark, up: Vec3, to: Vec3, radius: f32) -> bool {
    let eye = sphere::offset_dir(m.dir, -m.gaze, LENS.0, radius);
    let gap = |d: Vec3| sphere::arc_dist(d, eye, radius);
    let step = gap(sphere::offset_dir(up, to, 0.3, radius));
    step > GNOME_LENS || step > gap(up)
}

/// At his shoulder, on the side `from` is on: beside him and a little behind. That is where he is
/// sure to see who it was. Between him and his camera it would be a wall in front of the picture,
/// and in front of him it cannot have come from.
fn shoulder(m: &Mark, from: Vec3, radius: f32) -> Vec3 {
    let right = m.gaze.cross(m.dir);
    let side = if (from - m.dir).dot(right) < 0.0 { -right } else { right };
    sphere::offset_dir(m.dir, (side - m.gaze * 0.3).normalize_or(flat(from - m.dir, m.dir)), 2.0, radius)
}

/// What its touch takes out of somebody with so much left in him: never the last of it, however
/// much worse a cursed helmet makes it.
fn blow(damage: f32, hp: f32, frail: f32) -> f32 {
    damage.min((hp - 1.0).max(0.0) / frail)
}

/// Does the lamp of `m` shine on a point (from the core)?
pub fn lights(m: &Mark, at: Vec3, ground: &Ground) -> bool {
    let Some((way, reach)) = m.lamp else { return false };
    let lamp = m.pos + m.dir * 0.4;
    let to = at - lamp;
    to.length() < reach && flat(to, m.dir).angle_between(way) < 0.58 && !hidden(lamp, at, ground)
}

/// HOST: one step nearer, if nobody is looking.
#[allow(clippy::too_many_arguments)]
pub fn creep(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    run: Res<RunState>,
    mut astro: Astronauts,
    mut stones: ResMut<Stones>,
    mut q: Query<(Entity, &mut Enemy, &mut Gnome, &mut EnemyVis, &Transform, Has<Stunned>)>,
    mut hits: MessageWriter<PlayerHitMsg>,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<NeighbourTelemetry>,
    mut log: Local<bevy::platform::collections::HashMap<Entity, (u8, u8)>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || q.is_empty() {
        return;
    }
    let sun = Sun::of(&run);
    let marks = astro.marks();
    let ground = |d: Vec3| planet.surface(d);
    let rng = &mut rand::thread_rng();
    let others: Vec<(Entity, Vec3)> = q.iter().map(|(id, e, ..)| (id, e.dir)).collect();
    for (id, mut e, mut g, mut vis, tf, stunned) in &mut q {
        enemies::tick_enemy(&mut e, dt);
        // no teeth: its touch is below. And nobody pushes four metres of plaster about.
        e.contact_cd = e.contact_cd.max(0.3);
        e.knock *= 0.15;
        let up = e.dir;
        g.face = flat(g.face, up);
        if g.stone > 0.0 || !sun.is_night(up) {
            // MORNING
            let before = g.stone;
            g.stone += dt / GNOME_STONE_SECS;
            g.touch = None;
            let much = (g.stone.min(1.0) * 15.0) as u8;
            *vis = EnemyVis { state: g.pose | (much << 3), alt: 0.0, heading: g.face };
            if before < 1.0 && g.stone >= 1.0 {
                stones.list.push(Stone { dir: up, face: g.face, pose: g.pose, scale: e.scale });
                told.stones += 1;
            }
            // (he stands there twice for a moment, in the same place: a joiner's stone is on its way)
            if g.stone >= 1.3 {
                commands.entity(id).despawn();
            }
            continue;
        }
        let base = planet.surface_point(up);
        // a good piece of the hat, or the face
        let points = [base + up * e.scale * (TIP - 0.5), base + up * e.scale * MIDDLE];
        let lit = marks.iter().any(|m| points.iter().any(|p| lights(m, *p, &ground)));
        let seen = lit || marks.iter().any(|m| points.iter().any(|p| sees(m, *p, &ground)));
        if crate::dev_flag("--netlog") {
            // whose eyes and whose lamps, a bit for each astronaut
            let who = |f: &dyn Fn(&Mark, Vec3, &Ground) -> bool| {
                marks.iter().filter(|m| points.iter().any(|p| f(m, *p, &ground))).fold(0u8, |all, m| all | 1 << m.pid)
            };
            let now = (who(&sees), who(&lights));
            if log.insert(id, now) != Some(now) {
                info!("NEIGHBOUR gnome {id}: eyes {:04b}, lamps {:04b}", now.0, now.1);
            }
        }
        g.dazzled = if lit { GNOME_DAZZLED } else { (g.dazzled - dt).max(0.0) };
        g.rest = (g.rest - dt).max(0.0);
        if seen {
            g.seen += dt;
            (g.gone, g.near) = (0.0, 0.0);
        } else if g.dazzled > 0.0 {
            told.held += dt;
        }
        let still = seen || g.dazzled > 0.0 || stunned;
        let from = e.dir;
        let mut jumped = false;
        if let Some((left, spot)) = g.touch {
            if still {
                // caught, with its hand out
                g.touch = None;
                told.withdrawn += 1;
            } else if left > dt {
                g.touch = Some((left - dt, spot));
            } else {
                g.touch = None;
                g.near = 0.0;
                let caught: Vec<&Mark> =
                    marks.iter().filter(|m| m.height < 1.8 && sphere::arc_dist(m.dir, spot, planet.radius) < GNOME_TOUCH + PLAYER_RADIUS).collect();
                if let Some(m) = caught.iter().max_by(|a, b| a.dir.dot(up).total_cmp(&b.dir.dot(up))) {
                    // there it is
                    (g.rest, g.pose, jumped) = (GNOME_REST, FOUND_YOU, true);
                    let there = shoulder(m, up, planet.radius);
                    e.dir = props.resolve(there, 0.0, e.scale * 0.4, planet.radius).unwrap_or(there);
                    g.face = flat(m.dir - e.dir, e.dir);
                }
                for m in caught {
                    let away = flat(m.dir - e.dir, m.dir);
                    let away = if away == Vec3::ZERO { g.face } else { away };
                    let amount = blow(e.damage, m.hp, m.frail);
                    if amount > 0.0 {
                        hits.write(PlayerHitMsg { victim: m.entity, amount, from: tf.translation, attacker: Some(id), who: Some(crate::met::Who::Enemy(e.kind)) });
                    }
                    astro.throw(m.entity, away * GNOME_SHOVE.0, GNOME_SHOVE.1);
                    fx.write(say(NeighbourFx::Thrown { who: m.pid, vel: away * GNOME_SHOVE.0, pop: GNOME_SHOVE.1 }));
                    told.touched += 1;
                }
            }
        } else if !still && g.rest <= 0.0 {
            let Some(m) = nearest(up, &marks) else { continue };
            let arc = sphere::arc_dist(up, m.dir, planet.radius);
            let to = flat(m.dir - up, up);
            let known = g.seen >= MET;
            if to != Vec3::ZERO {
                g.face = to;
            }
            g.near = if known && arc <= GNOME_REACH { g.near + dt } else { 0.0 };
            if g.near > GNOME_PATIENCE && m.height < 1.0 {
                g.touch = Some((GNOME_WINDUP, m.dir));
                commands.spawn((
                    enemies::telegraph_bundle(
                        &planet,
                        Telegraph { timer: GNOME_WINDUP, max: GNOME_WINDUP, radius: GNOME_TOUCH, damage: 0.0, dir: m.dir, ring: false },
                    ),
                    TelegraphOwner(id),
                ));
                told.reached += 1;
            } else if arc > if known { GNOME_STANDS } else { GNOME_SHY } && marks.iter().all(|k| clear_of_the_lens(k, up, to, planet.radius)) {
                // straight at him, but not through one another: they like to stand round somebody
                let mut way = to;
                for (o, dir) in &others {
                    let gap = sphere::arc_dist(up, *dir, planet.radius);
                    if *o != id && gap < 4.5 {
                        way += flat(up - *dir, up) * (4.5 - gap) * 0.5;
                    }
                }
                let speed = e.speed * (1.0 - e.slow);
                stroll(&mut e, way.normalize_or_zero(), speed, &props, &planet, dt);
                let step = sphere::arc_dist(from, e.dir, planet.radius);
                told.crept += step;
                let first = g.gone < 1.0;
                g.gone += step;
                if first && g.gone >= 1.0 {
                    // the next time you look it stands differently, and the nearer the worse
                    let new: &[u8] = match arc {
                        x if x > 20.0 => &[FOLDED, TILTED],
                        x if x > 9.0 => &[TILTED, WAVES, LEANS],
                        _ => &[LEANS, GIGGLES],
                    };
                    let i = rng.gen_range(0..new.len());
                    g.pose = if new[i] == g.pose { new[(i + 1) % new.len()] } else { new[i] };
                }
            }
        }
        if seen && !jumped {
            told.caught_moving += sphere::arc_dist(from, e.dir, planet.radius);
        }
        *vis = EnemyVis { state: g.pose | if g.touch.is_some() { REACHES } else { 0 }, alt: 0.0, heading: g.face };
    }
}

/// EVERY machine: a hand that is not out any more takes its warning with it. (A joiner's warning
/// gets there a moment before the news of the hand.)
pub fn withdraw(mut commands: Commands, rings: Query<(Entity, &Telegraph, &TelegraphOwner)>, gnomes: Query<(&Enemy, &EnemyVis)>) {
    for (id, t, owner) in &rings {
        let Ok((e, vis)) = gnomes.get(owner.0) else { continue };
        if e.kind == EnemyKind::Tidewalker && vis.state & REACHES == 0 && t.max - t.timer > 0.25 {
            commands.entity(id).try_despawn();
        }
    }
}

// ─── what the sun leaves of them ────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stone {
    pub dir: Vec3,
    pub face: Vec3,
    pub pose: u8,
    pub scale: f32,
}

/// Every gnome the sun has found on this world. The host's; a joiner is told with the run's snapshot
/// (`net::RunSnapMsg::stones`), so that he who comes late runs into them like everybody else.
#[derive(Resource, Default, Debug)]
pub struct Stones {
    /// Which world they stand on (run seed, stage).
    pub of: Option<(u64, usize)>,
    pub list: Vec<Stone>,
}

/// Size, pose and which way round, in one number a float carries exactly enough of: 64 steps of
/// size, 8 poses, and an angle.
const SIZES: f32 = 20.0;

impl Stones {
    pub fn to_wire(&self) -> Vec<[f32; 4]> {
        self.list
            .iter()
            .map(|s| {
                let (t, b) = sphere::tangent_frame(s.dir);
                let yaw = s.face.dot(b).atan2(s.face.dot(t)).rem_euclid(TAU).min(TAU - 1e-3);
                [s.dir.x, s.dir.y, s.dir.z, (s.scale * SIZES).round() * 64.0 + s.pose as f32 * 8.0 + yaw]
            })
            .collect()
    }

    pub fn adopt(&mut self, wire: &[[f32; 4]], of: (u64, usize)) {
        self.of = Some(of);
        self.list = wire
            .iter()
            .map(|w| {
                let dir = Vec3::new(w[0], w[1], w[2]).normalize_or(Vec3::Y);
                let (t, b) = sphere::tangent_frame(dir);
                let (size, rest) = ((w[3] / 64.0).floor(), w[3].rem_euclid(64.0));
                let (pose, yaw) = ((rest / 8.0).floor(), rest.rem_euclid(8.0));
                Stone { dir, face: t * yaw.cos() + b * yaw.sin(), pose: pose as u8 & POSE, scale: size / SIZES }
            })
            .collect();
    }
}

#[derive(Component)]
pub struct StoneGnome;

/// EVERY machine: there he stands, in the way like any other rock.
pub fn set_in_stone(
    mut commands: Commands,
    run: Res<RunState>,
    role: Res<crate::net::NetRole>,
    assets: Option<Res<EnemyAssets>>,
    planet: Res<CurrentPlanet>,
    mut stones: ResMut<Stones>,
    mut props: ResMut<PropColliders>,
    up: Query<(), With<StoneGnome>>,
) {
    let here = Some((run.run_seed, run.stage));
    if stones.of != here {
        if role.simulates() {
            *stones = Stones { of: here, list: Vec::new() };
        }
        return;
    }
    let Some(assets) = assets else { return };
    for s in stones.list.iter().skip(up.iter().count()) {
        let kind = EnemyKind::Tidewalker;
        commands.spawn((
            StoneGnome,
            crate::horde::body(assets.meshes[&kind].clone(), assets.mats[&kind].clone()),
            crate::horde::statue(s.pose),
            stand(&planet, s.dir, s.face, s.scale),
            StageScoped,
        ));
        props.0.push(crate::planet::PropCollider { dir: s.dir, radius: GNOME_STONE.0 * s.scale, height: GNOME_STONE.1 * s.scale });
    }
}

/// On its feet at `dir`, facing `face`.
pub fn stand(planet: &CurrentPlanet, dir: Vec3, face: Vec3, scale: f32) -> Transform {
    Transform::from_translation(planet.surface_point(dir) + dir * (0.6 * scale)).with_rotation(sphere::frame_quat(dir, face)).with_scale(Vec3::splat(scale))
}

/// HOST: a dust devil takes whoever is light enough. Him nobody has ever seen go anywhere.
pub fn too_heavy(taken: On<Add, Aloft>, q: Query<&Enemy>, mut commands: Commands) {
    if q.get(taken.entity).is_ok_and(|e| matches!(e.kind, EnemyKind::Tidewalker | EnemyKind::ChorusNode)) {
        commands.entity(taken.entity).try_remove::<Aloft>();
    }
}

/// EVERY machine: something to stand behind. What was shot at you stops at it.
pub fn cover(mut commands: Commands, planet: Res<CurrentPlanet>, stones: Res<Stones>, shots: Query<(Entity, &EnemyProjectile, &Transform)>) {
    if stones.list.is_empty() {
        return;
    }
    for (id, shot, tf) in &shots {
        let high = tf.translation.length() - planet.surface(shot.dir);
        let hit = stones.list.iter().find(|s| high < GNOME_STONE.1 * s.scale && sphere::arc_dist(shot.dir, s.dir, planet.radius) < GNOME_STONE.0 * s.scale + 0.2);
        if hit.is_some() {
            let (at, up) = (tf.translation, shot.dir);
            crate::fx::draw(&mut commands, move |bits| bits.shatter(at, up, Vec3::new(0.42, 0.41, 0.42), 5));
            commands.entity(id).try_despawn();
        }
    }
}

pub fn self_check() -> Result<(), String> {
    let here = Stone { dir: Vec3::new(0.3, -0.8, 0.52).normalize(), face: Vec3::ZERO, pose: WAVES, scale: 1.75 };
    let (t, b) = sphere::tangent_frame(here.dir);
    for a in [0.0, 1.0, 3.1, 6.2] {
        let s = Stone { face: t * f32::cos(a) + b * f32::sin(a), ..here };
        let mut back = Stones::default();
        back.adopt(&Stones { of: None, list: vec![s] }.to_wire(), (7, 1));
        let Some(r) = back.list.first() else { return Err("a stone gnome got lost on the wire".into()) };
        if r.pose != s.pose || (r.scale - s.scale).abs() > 0.03 || r.face.dot(s.face) < 0.999 || r.dir.dot(s.dir) < 0.99999 {
            return Err(format!("a stone gnome came over the wire as another one: {s:?} -> {r:?}"));
        }
    }
    if [(30.0, 100.0, 1.0), (30.0, 30.0, 1.0), (30.0, 31.0, 2.0), (30.0, 0.5, 2.0)].iter().any(|(d, hp, frail)| hp - blow(*d, *hp, *frail) * frail < hp.min(0.99)) {
        return Err("the touch of a gnome kills".into());
    }
    // what his camera has in the picture, on the flat
    let flat_world = |_: Vec3| 1000.0;
    let up = Vec3::Y;
    let m = Mark {
        entity: Entity::PLACEHOLDER,
        pid: 0,
        dir: up,
        pos: up * 1000.6,
        height: 0.0,
        hp: 1.0,
        frail: 1.0,
        gaze: Vec3::X,
        lamp: Some((Vec3::X, FLASHLIGHT_RANGE)),
        hidden: false,
    };
    let at = |way: Vec3, arc: f32| {
        let d = sphere::offset_dir(up, way, arc, 1000.0);
        d * 1002.0
    };
    if !sees(&m, at(Vec3::X, 20.0), &flat_world) || !lights(&m, at(Vec3::X, 20.0), &flat_world) {
        return Err("a gnome right in front of him in the light is not seen".into());
    }
    if sees(&m, at(Vec3::NEG_X, 20.0), &flat_world) || lights(&m, at(Vec3::NEG_X, 20.0), &flat_world) {
        return Err("he sees a gnome behind his back".into());
    }
    if sees(&m, at(Vec3::NEG_X, LENS.0 - 0.5), &flat_world) {
        return Err("he sees a gnome that stands right under his camera".into());
    }
    if !sees(&m, at((Vec3::X + Vec3::Z * 0.8).normalize(), 20.0), &flat_world) || lights(&m, at((Vec3::X + Vec3::Z * 0.8).normalize(), 20.0), &flat_world) {
        return Err("the edge of his picture is not wider than his lamp".into());
    }
    let small = |_: Vec3| 64.0;
    let far = |arc: f32| sphere::offset_dir(up, Vec3::X, arc, 64.0) * (64.0 + 3.0);
    let near = Mark { pos: up * 64.6, ..m };
    if !sees(&near, far(25.0), &small) || sees(&near, far(60.0), &small) {
        return Err("a gnome is seen through the edge of the world, or not over it".into());
    }
    // wherever it came from, he sees who it was, and it does not stand between him and his camera
    for a in [0.3, 1.6, 2.8, 3.3, 4.7, 6.0] {
        let from = sphere::offset_dir(up, Quat::from_axis_angle(up, a) * Vec3::X, 8.0, 64.0);
        let there = shoulder(&near, from, 64.0) * 66.0;
        let aside = flat(there - near.pos + near.gaze * LENS.0, up).angle_between(near.gaze);
        if !sees(&near, there, &small) || aside < 0.2 {
            return Err(format!("a gnome that touched him from {a:.1} rad stands where he cannot see it, or him"));
        }
    }
    Ok(())
}
