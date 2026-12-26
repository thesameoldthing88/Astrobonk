//! Everybody he has ever been.
//!
//! Each machine shows its own player his own: whoever sat at it as the last twelve runs ended
//! (`save::MetaSave::runs`), the oldest in front. Somebody who has yet to end one sees one man,
//! and that is himself.
//!
//! They are not on this world, nor on any: they walk round him, on nothing, as far away as makes a
//! man the size of a mountain, with their feet below his horizon. Like mountains they come no
//! nearer when he runs. And they are only there because of the snow: the pass that draws it
//! (`toon_outline.wgsl`) lets through what is bigger than the world, as badly as a set lets through
//! a station from too far away.

use super::{lift, snow, SIGHT};
use crate::bits::Bits;
use crate::config::{PLAYER_HEIGHT, PLAYER_RUN_SPEED};
use crate::content::characters::SuitKind;
use crate::events::{ramp, roll, Event, EventKind};
use crate::milo::{self, Drive, Face, Milo, MiloPart, Puppet, Still};
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::{LocalPlayer, PlayerRig};
use crate::run::PlayerState;
use crate::save::MetaSave;
use crate::sphere;
use crate::toon::ToonInk;
use crate::worn::Worn;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// How far off and how tall they are, and how far below his eyes their feet are, metres.
const FAR: f32 = 160.0;
const TALL: f32 = 100.0;
const DOWN: f32 = 90.0;
/// They walk two abreast, more or less: every other one of them so many times as far off.
const BEHIND: f32 = 1.42;
/// Between one and the next, and how fast they go round him, degrees (a second).
const APART: f32 = 13.0;
const PACE: f32 = 6.8;
/// Where the last of them is as they come up out of the snow (degrees from the middle of the picture,
/// less than nothing: to the left), and when that is.
const FROM: f32 = -34.0;
const BEGINS: f32 = 2.4;
/// He slows down, stands, and goes on: from when to when each.
const STOPS: (f32, f32) = (6.2, 7.4);
const GOES_ON: (f32, f32) = (9.3, 10.3);
/// They come through, and are lost again.
const THROUGH: ((f32, f32), (f32, f32)) = ((2.5, 4.4), (10.8, 12.9));
/// Metres (of a man his own size) one stride of two steps takes him, at a walk; and what share of
/// his run that walk is.
const STRIDE: f32 = 1.75;
const WALK: f32 = 0.42;
/// How far he bends his head to see who is standing there, radians.
const BOWS: f32 = 0.26;
/// Pictures of snow a second; and where nothing may flicker.
const PICTURES: (f32, f32) = (18.0, 3.0);

/// Where they are, for everybody who looks at them.
#[derive(Resource, Default)]
pub struct Parade {
    /// Which whiteout this is about; and the middle of the picture as they came, carried along over
    /// the ground as he goes.
    seed: Option<u32>,
    ahead: Vec3,
    up: Vec3,
    /// Toward where they are looking.
    gaze: Option<Vec3>,
    /// Who is still to be dressed.
    waiting: Vec<(usize, (SuitKind, Worn))>,
}

impl Parade {
    pub fn gaze(&self) -> Option<Vec3> {
        self.gaze
    }
}

/// One of them. The last is number nought, and the others walk ahead of him.
#[derive(Component)]
pub struct Passer(usize);

pub fn register(app: &mut App) {
    app.init_resource::<Parade>()
        .add_systems(Update, (rehearse, gather).run_if(in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>)))
        .add_systems(
            PostUpdate,
            (walk_past.run_if(resource_exists::<CurrentPlanet>), let_it_snow)
                .chain()
                .after(crate::player::camera_rig)
                .before(bevy::transform::TransformSystems::Propagate),
        );
}

/// Degrees the last of them has gone since they began.
fn gone(age: f32) -> f32 {
    // a man does not stop like a machine: this is the area under a curve with no corners in it
    let easing = |(a, b): (f32, f32), t: f32| {
        let (h, u) = (b - a, ((t - a) / (b - a)).clamp(0.0, 1.0));
        h * (u * u * u - 0.5 * u * u * u * u) + (t - b).max(0.0)
    };
    ((age - BEGINS).max(0.0) - easing(STOPS, age) + easing(GOES_ON, age)) * PACE
}

/// How much of his pace the last of them has just now, 0..1.
fn pace(age: f32) -> f32 {
    1.0 - ramp(STOPS.0, STOPS.1, age) + ramp(GOES_ON.0, GOES_ON.1, age)
}

/// How far he has turned to look at him, 0..1.
fn turned(age: f32) -> f32 {
    ramp(STOPS.0 + 0.7, STOPS.1 + 0.5, age) * (1.0 - ramp(GOES_ON.0 - 0.2, GOES_ON.1 + 0.2, age))
}

/// Degrees from the middle of the picture at which number `i` is.
fn bearing(i: usize, age: f32, seed: u32) -> f32 {
    if i == 0 {
        return FROM + gone(age);
    }
    // (nobody walks in step with anybody, or a pace behind him to the inch)
    let own = 2.5 * (roll(seed, i as u32, 0) - 0.5);
    FROM + APART * i as f32 + own + (age - BEGINS).max(0.0) * PACE * (0.985 + 0.03 * roll(seed, i as u32, 1))
}

/// Who walks past somebody with this save, and what he had on, the last of them first.
fn who(save: &MetaSave, himself: (SuitKind, Worn)) -> Vec<(SuitKind, Worn)> {
    let mut all: Vec<_> = save.been().collect();
    if all.is_empty() {
        all.push(himself);
    }
    all
}

/// As a stage begins that has whiteouts: everybody tries on his suit once behind the curtain, so
/// that nobody has to be sewn into one while the picture waits.
#[allow(clippy::too_many_arguments)]
fn rehearse(
    mut commands: Commands,
    planet: Res<CurrentPlanet>,
    save: Res<MetaSave>,
    me: Query<&PlayerState, With<LocalPlayer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tried: Local<(Option<Entity>, bool)>,
) {
    let (fitting, due) = &mut *tried;
    if let Some(e) = fitting.take() {
        commands.entity(e).try_despawn();
    }
    if planet.is_changed() {
        *due = planet.kind == EventKind::Whiteout.row().world;
    }
    let Some(me) = me.iter().next().filter(|_| *due) else { return };
    *due = false;
    let root = commands.spawn((Transform::IDENTITY, Visibility::Hidden, StageScoped)).id();
    let mut had = Vec::new();
    for (suit, worn) in who(&save, (me.character, me.worn)) {
        if !had.contains(&(suit, worn)) {
            had.push((suit, worn));
            let one = commands.spawn((Puppet::default(), Transform::IDENTITY, Visibility::Inherited, ChildOf(root))).id();
            milo::build(&mut commands, one, &mut meshes, &mut materials, suit.look_in(worn), milo::Beam::Off);
        }
    }
    *fitting = Some(root);
}

/// They take their places while there is only snow to see: one a frame.
fn gather(
    mut commands: Commands,
    event: Res<Event>,
    save: Res<MetaSave>,
    me: Query<&PlayerState, With<LocalPlayer>>,
    mut parade: ResMut<Parade>,
    there: Query<Entity, With<Passer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let on = event.on(EventKind::Whiteout);
    if parade.seed != on.map(|o| o.seed) {
        for e in &there {
            commands.entity(e).try_despawn();
        }
        *parade = Parade { seed: on.map(|o| o.seed), ..default() };
        if let (Some(_), Some(me)) = (on, me.iter().next()) {
            parade.waiting = who(&save, (me.character, me.worn)).into_iter().enumerate().collect();
        }
    }
    if let Some((place, (suit, worn))) = parade.waiting.pop() {
        let e = commands.spawn((Passer(place), Puppet { face: Some(Face::Open), ..default() }, Transform::IDENTITY, Visibility::Hidden, StageScoped)).id();
        milo::build(&mut commands, e, &mut meshes, &mut materials, suit.look_in(worn), milo::Beam::Off);
    }
}

/// Round him, wherever he goes. After the lens has been put where it goes.
#[allow(clippy::type_complexity)]
fn walk_past(
    mut commands: Commands,
    event: Res<Event>,
    lens: Query<&Transform, With<PlayerRig>>,
    mut parade: ResMut<Parade>,
    mut q: Query<(Entity, &Passer, &mut Transform, &mut Puppet, &mut Visibility, Option<&Milo>), Without<PlayerRig>>,
    mut heads: Query<&mut Transform, (With<MiloPart>, Without<Passer>, Without<PlayerRig>)>,
    cast: Query<(Entity, &Mesh3d), Without<NotShadowCaster>>,
    kids: Query<&Children>,
) {
    parade.gaze = None;
    let (Some(on), Ok(lens)) = (event.on(EventKind::Whiteout), lens.single()) else { return };
    let up = lens.translation.normalize_or(Vec3::Y);
    let level = |v: Vec3| crate::events::level(v, up);
    if on.age < BEGINS || parade.ahead == Vec3::ZERO {
        // (it is his picture that they walk through, whichever way he is looking)
        parade.ahead = level(lens.forward().as_vec3());
    } else {
        parade.ahead = level(Quat::from_rotation_arc(parade.up, up) * parade.ahead);
    }
    parade.up = up;
    let ahead = parade.ahead;
    if ahead == Vec3::ZERO {
        return;
    }
    let toward = |deg: f32| Quat::from_axis_angle(up, -deg.to_radians()) * ahead;
    parade.gaze = Some(toward(bearing(0, on.age, on.seed) + 6.0));
    let there = on.age > BEGINS - 0.2 && on.age < THROUGH.1 .1 + 0.4;
    let size = TALL / PLAYER_HEIGHT;
    for (e, Passer(i), mut tf, mut pup, mut vis, milo) in &mut q {
        vis.set_if_neq(if there { Visibility::Visible } else { Visibility::Hidden });
        if !there {
            continue;
        }
        // (nothing so far away may throw a shadow on the ground he stands on)
        for part in kids.iter_descendants(e).filter(|p| cast.contains(*p)) {
            commands.entity(part).try_insert(NotShadowCaster);
        }
        let (i, own) = (*i, |what: u32| roll(on.seed, *i as u32, what));
        let at = toward(bearing(i, on.age, on.seed));
        let far = FAR * if i % 2 == 1 { BEHIND } else { 1.0 } * if i == 0 { 1.0 } else { 0.98 + 0.08 * own(2) };
        tf.translation = lens.translation + at * far - up * (DOWN * far / FAR - 0.5 * TALL);
        tf.scale = Vec3::splat(size);
        // the way he is going, or his face to whoever is standing down there
        let (way, his) = (at.cross(up), if i == 0 { pace(on.age) } else { 1.0 });
        let looks = Quat::from_axis_angle(up, -std::f32::consts::FRAC_PI_2 * if i == 0 { turned(on.age) } else { 0.0 }) * way;
        tf.rotation = sphere::frame_quat(up, looks);
        // (and there is a long way down to him)
        if let Some(mut head) = milo.filter(|_| i == 0).and_then(|m| heads.get_mut(m.head()).ok()) {
            head.rotation *= Quat::from_rotation_x(-BOWS * turned(on.age));
        }
        // a stride is a stride: as far as he has got, in legs of his own length
        let walked = if i == 0 { gone(on.age) } else { (on.age - BEGINS).max(0.0) * PACE };
        let phase = (walked.to_radians() * far / (STRIDE * size) + own(3)).fract();
        pup.drive = Drive { vel: Vec2::new(0.0, WALK * PLAYER_RUN_SPEED * his), ..default() };
        pup.still = Some(Still { phase: Some(phase), ..default() });
    }
}

/// Where the edge of the world runs through the picture: how far down it is in the middle (0 the
/// top, 1 the bottom), and how much further at the sides, times the square of the way there.
fn horizon(lens: &Transform, radius: f32, glass: &PerspectiveProjection) -> (f32, f32) {
    let up = lens.translation.normalize_or(Vec3::Y);
    let ahead = crate::events::level(lens.forward().as_vec3(), up);
    let dip = (radius / lens.translation.length().max(radius)).acos();
    let high = (0.5 * glass.fov).tan();
    let see = |deg: f32| {
        let v = lens.rotation.inverse() * (Quat::from_axis_angle(up, deg.to_radians()) * ahead * dip.cos() - up * dip.sin());
        let z = (-v.z).max(0.05);
        Vec2::new(0.5 * v.x / z / high / glass.aspect_ratio, 0.5 - 0.5 * v.y / z / high)
    };
    let (middle, side) = (see(0.0), see(32.0));
    (middle.y, (side.y - middle.y) / (side.x * side.x).max(0.01))
}

/// What the picture has of it just now, for the pass that draws it.
fn let_it_snow(
    time: Res<Time>,
    event: Res<Event>,
    bits: Res<Bits>,
    planet: Option<Res<CurrentPlanet>>,
    mut lens: Query<(&mut ToonInk, &Transform, &Projection), With<PlayerRig>>,
) {
    let (mut snowing, mut signal) = (Vec4::ZERO, Vec4::ZERO);
    if let Some(on) = event.on(EventKind::Whiteout) {
        let (sky, far) = snow(on.age);
        // (as thin a skin of it as there is room for: at its nearest it begins at nine metres)
        let from = far - 5.0 * (far / SIGHT).sqrt();
        // where nothing may flicker, the snow falls slowly and is nearly one grey
        let pictures = if bits.calm { PICTURES.1 } else { PICTURES.0 };
        snowing = Vec4::new(sky, from, far, (time.elapsed_secs_wrapped() * pictures).floor() % 997.0);
        let ((a, b), (c, d)) = THROUGH;
        signal = Vec4::new(ramp(a, b, on.age) * (1.0 - ramp(c, d, on.age)), if bits.calm { 1.0 } else { 0.0 }, 0.0, 0.0);
    }
    for (mut ink, tf, projection) in &mut lens {
        if let (true, Some(planet), Projection::Perspective(glass)) = (snowing != Vec4::ZERO, &planet, projection) {
            let (middle, sides) = horizon(tf, planet.radius, glass);
            (signal.z, signal.w) = (middle, sides);
        }
        if ink.snow != snowing || ink.signal != signal {
            (ink.snow, ink.signal) = (snowing, signal);
        }
    }
}

pub fn self_check() -> Result<(), String> {
    // somebody new sees himself; somebody old sees the last twelve he has been, and the newest last
    let mut save = MetaSave::default();
    let boat = Worn { hat: Some(crate::content::hats::HatKind::PaperBoat), ..default() };
    if who(&save, (SuitKind::Yuki, boat)) != [(SuitKind::Yuki, boat)] {
        return Err("whiteout: a first-time player does not see himself".into());
    }
    for i in 0..30 {
        let worn = if i == 29 { boat } else { default() };
        save.write_down(crate::save::Past { suit: SuitKind::ALL[i % SuitKind::ALL.len()], worn, ..default() }, false);
    }
    let all = who(&save, (SuitKind::Buzz, default()));
    if all.len() != crate::save::LAST || all[0] != (SuitKind::ALL[29 % SuitKind::ALL.len()], boat) {
        return Err(format!("whiteout: {} walk past, the last of them {:?}", all.len(), all.first()));
    }
    // he stops nearly in the middle of the picture, while they stand still, and stays a while
    let (stood, left) = (FROM + gone(STOPS.1), FROM + gone(GOES_ON.0));
    if !(-12.0..=2.0).contains(&stood) || (stood - left).abs() > 0.05 || STOPS.1 < super::SPELL.0 || GOES_ON.0 > super::SPELL.1 || GOES_ON.0 - STOPS.1 < 1.5 {
        return Err(format!("whiteout: the last of them stands at {stood:.1} degrees, then at {left:.1}"));
    }
    for i in 0..200 {
        let age = i as f32 * 0.08;
        let (a, b) = (gone(age), gone(age + 0.01));
        if b < a - 1e-3 || ((b - a) * 100.0 - PACE * pace(age) * f32::from(u8::from(age > BEGINS))).abs() > 0.4 && (age - BEGINS).abs() > 0.02 {
            return Err(format!("whiteout: the last of them jumps at {age:.2} s"));
        }
        // nobody walks into the back of anybody
        for i in 1..crate::save::LAST {
            if bearing(i, age, 5) - bearing(i - 1, age, 5) < 6.0 {
                return Err(format!("whiteout: number {i} is on the heels of the one in front at {age:.2} s"));
            }
        }
    }
    // the edge of the world is where the shader thinks it is: in the middle for somebody who looks
    // straight at it, and lower at the sides
    let glass = PerspectiveProjection { fov: 58f32.to_radians(), aspect_ratio: 16.0 / 9.0, ..default() };
    let eye = Vec3::Y * 58.0;
    let edge = Vec3::new(0.0, 54.0 * 54.0 / 58.0, -(54.0f32 * 54.0 - (54.0f32 * 54.0 / 58.0).powi(2)).sqrt());
    let (middle, sides) = horizon(&Transform::from_translation(eye).looking_at(edge, Vec3::Y), 54.0, &glass);
    if (middle - 0.5).abs() > 0.002 || !(0.1..1.2).contains(&sides) {
        return Err(format!("whiteout: the horizon is at {middle:.3}, and {sides:.3} lower at its sides"));
    }
    // and the lens is up for it
    if lift(STOPS.1) < 0.99 || lift(GOES_ON.0) < 0.99 {
        return Err("whiteout: he stops, and nobody is looking".into());
    }
    Ok(())
}
