//! ECLIPSE. Over the Moon, once in a while, the Earth comes between him and the sun.
//!
//! Two seconds in, its edge touches the sun. The horde stops where it is and looks up, and for a
//! second and a half everybody can be hit for nothing. Then the light goes: a shadow with a hard
//! edge crosses the world from one side to the other, and what is left is a thin ring of fire round
//! a black ball (every sunset on Earth, all at once), a sunset all the way round the horizon, the
//! edges of things, and eyes. In the middle of the black there is one light on. At nineteen seconds
//! a bead of sun breaks out at the rim, and the day comes back the way it went.
//!
//! **Night.** While the shadow is on the world it is night everywhere: [`shade`] rides on the run
//! ([`cast_shade`]) and `daynight::Sun` counts it in, so the horde is as fast as at night, comes in
//! as close, pays as well, and Nightfall works. It is one question with one answer, so whoever is
//! on the night side already gets nothing twice.
//!
//! **Where.** The real sun may be over anybody's head or under his feet, and the most beautiful
//! thing in the sky is no use behind him. So for these twenty-four seconds the sky is a stage
//! ([`Show`]): sun and Earth come to where he is looking as it begins, low over the horizon, and
//! stay there however far he runs round this small world. Every machine does that for its own
//! astronaut. What the rules know of it (when it is dark) is the same on all of them; the light on
//! the ground comes from where that machine's sun is, only higher, for from where it hangs in the
//! picture it would not reach his feet.

use super::{along, ramp, Event, EventKind};
use crate::config::*;
use crate::content::planets::PlanetKind;
use crate::daynight::{self, Sun};
use crate::messages::Sfx;
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player, PlayerRig};
use crate::run::{RunPhase, RunState};
use crate::sphere;
use bevy::prelude::*;

/// Seconds of it: the Earth touches the sun; the horde stops and looks up, and goes on; the
/// shadow comes over the horizon, has reached him, and has the whole world.
const TOUCH: f32 = 2.0;
pub const LOOK_UP: (f32, f32) = (3.55, 5.25);
const FALLS: (f32, f32, f32) = (4.35, 5.25, 5.90);
/// The bead of sun at the rim, and the light on its way back: over the horizon, everywhere.
pub const DIAMOND: f32 = 19.0;
const DAWNS: (f32, f32) = (19.35, 20.90);
/// ...at which some of them are still in the middle of something.
const CAUGHT: (f32, f32) = (19.75, 20.20);
pub const DAWN: f32 = 24.0 - DIAMOND;

/// Where the sun hangs over his horizon, and where the light on the ground comes from (radians
/// over level). His own horizon lies some twenty degrees under level, so this is in the picture.
const HANGS: f32 = -0.165;
const LIGHTS: f32 = 0.31;
/// And where the ring's own light comes from: so low that it only reaches what leans toward it. That
/// is every crater's far wall, and the ground from a few steps in front of him on, more of it the
/// nearer it is to the horizon: whoever comes from there has it at his back.
const GLOWS: f32 = 0.022;
/// How far to the side of where he looks as it begins (radians, on the side the Earth is on
/// anyway). The middle of the sky is where the banner hangs and where Mission Control talks; and a
/// thing like this is not hung in the middle of a picture.
const ASIDE: (f32, f32) = (0.40, 0.50);
/// How much bigger the Earth is while it is up there with the sun.
const SWELLS: f32 = 1.16;
/// Which way it goes over the sun (right, up), the way the shadow goes over the ground.
const WAY: Vec2 = Vec2::new(0.92, 0.392);

// ─── the rules ──────────────────────────────────────────────────────────────

/// How much of the daylight is held back, 0..1, as the rules see it: everywhere at once. (Across
/// the ground it goes in a second and a half, which is nobody's advantage.)
pub fn shade(age: f32) -> f32 {
    ramp(FALLS.0, FALLS.2, age) * (1.0 - ramp(DAWNS.0, DAWNS.1, age))
}

/// They stand still and look up; and for the blink of an eye when they are found out.
pub fn spellbound(age: f32) -> bool {
    (LOOK_UP.0..LOOK_UP.1).contains(&age) || (CAUGHT.0..CAUGHT.1).contains(&age)
}

/// How much of the band has stopped to look: all of it as they look up, and for one breath before
/// the light comes back. In the dark it plays on, a long way off.
pub fn still(age: f32) -> f32 {
    along(&[(LOOK_UP.0, 0.0), (LOOK_UP.0 + 0.3, 1.0), (6.4, 1.0), (9.5, 0.42), (DIAMOND - 1.3, 0.42), (DIAMOND - 0.3, 1.0), (DIAMOND + 1.0, 0.95), (21.6, 0.0)], age).clamp(0.0, 1.0)
}

/// What is heard, at what second of it: everybody breathes in as they look up, and it is dark when
/// they are done; he says what one says; a bead of sun; and that was that.
pub const HEARD: [(f32, Sfx); 4] = [(LOOK_UP.0, Sfx::Umbra), (FALLS.1 + 0.35, Sfx::Gasp), (DIAMOND, Sfx::Diamond), (DAWNS.1 + 0.6, Sfx::Sigh)];

/// Every machine: what `daynight::Sun` is told.
pub fn cast_shade(event: Res<Event>, mut run: ResMut<RunState>) {
    let want = event.on(EventKind::Eclipse).map_or(0.0, |o| shade(o.age));
    if run.shade != want {
        run.shade = want;
    }
}

// ─── the picture ────────────────────────────────────────────────────────────

/// The eclipse as this machine stages it, for whoever draws a part of it: the sky, the light, the
/// ink, the crowd. Everything in it is nothing while there is none.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Show {
    /// How far the sky has become a stage, 0..1.
    pub on: f32,
    /// Toward the sun's disc and toward the Earth, as they are drawn; and toward where the light
    /// on the ground comes from.
    pub disc: Vec3,
    pub earth: Vec3,
    pub light: Vec3,
    /// The Earth's size and which way it is turned (`sky::earth_axes`): the light in the window
    /// faces us.
    pub swell: f32,
    pub turned: f32,
    /// The share of the sun's own light that is left, before the shadow gets to it.
    pub lux: f32,
    /// How dark it is: the air's daylight and the light from everywhere.
    pub dark: f32,
    /// The ring of fire, the bead at its rim.
    pub ring: f32,
    pub diamond: f32,
    /// Toward where the ring's own light on the ground comes from.
    glow: Vec3,
    /// How far across the world the shadow has got (metres along [`WAY`]): its near and far edge.
    front: Option<(f32, f32)>,
    /// `WAY`, laid across the light.
    across: Vec3,
    /// Level, toward it, where he stands.
    az: Vec3,
    seed: Option<u32>,
}

impl Show {
    /// Which way everybody is looking.
    pub fn gaze(&self) -> Option<Vec3> {
        (self.on > 0.0).then_some(self.disc)
    }
}

/// The big thing with a straight edge that goes past the sun, so that a shadow with a straight
/// edge goes over the world (`ground` hangs it up with the rest of what the sun alone can see).
#[derive(Component)]
pub struct Blind;

/// How far the blind reaches, m; and how far out toward the sun it stands.
pub const BLIND: f32 = 420.0;
const BLIND_OUT: f32 = 130.0;

pub fn register_looks(app: &mut App) {
    app.init_resource::<Show>()
        .add_systems(
            Update,
            (stage_the_sky, draw_the_blind)
                .chain()
                .before(daynight::apply_sky)
                .run_if(in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>)),
        )
        .add_systems(Update, keep_clear.after(stage_the_sky).run_if(in_state(crate::AppState::InRun)))
        .add_systems(OnExit(crate::AppState::InRun), curtain);
}

/// Its place on the glass, as long as it is dark: nothing is printed over it, and no marker stops there (they
/// both go by what is taken: `ui::radio`, `ui::markers`).
#[derive(Component)]
pub struct Behold;

/// How far it reaches, degrees from its middle: the Earth, the fire round it, and a little air.
const REACHES: f32 = 8.6;

/// Keep [`Behold`] where the lens has it.
fn keep_clear(
    mut commands: Commands,
    show: Res<Show>,
    scale: Res<UiScale>,
    cam: Query<(&Camera, &GlobalTransform, &Projection), With<PlayerRig>>,
    mut there: Query<(Entity, &mut Node), With<Behold>>,
) {
    let place = cam.single().ok().filter(|_| show.on > 0.5 && show.ring.max(show.dark) > 0.0).and_then(|(cam, at, lens)| {
        let Projection::Perspective(lens) = lens else { return None };
        let size = cam.logical_viewport_size()? / scale.0.max(0.01);
        let mid = cam.world_to_viewport(at, at.translation() + show.earth * 100.0).ok()? / scale.0.max(0.01);
        let half = REACHES.to_radians().tan() / (lens.fov * 0.5).tan() * size.y * 0.5;
        (mid.cmpgt(Vec2::splat(-half)).all() && mid.cmplt(size + half).all()).then_some((mid - half, half * 2.0))
    });
    match (place, there.iter_mut().next()) {
        (Some((at, wide)), Some((_, mut n))) => {
            // (not every time he moves his head by a hair)
            let far = |a: Val, b: f32| if let Val::Px(a) = a { (a - b).abs() > 5.0 } else { true };
            if far(n.left, at.x) || far(n.top, at.y) {
                (n.left, n.top, n.width, n.height) = (Val::Px(at.x.round()), Val::Px(at.y.round()), Val::Px(wide), Val::Px(wide));
            }
        }
        (Some((at, wide)), None) => {
            let n = Node { position_type: PositionType::Absolute, left: Val::Px(at.x), top: Val::Px(at.y), width: Val::Px(wide), height: Val::Px(wide), ..default() };
            commands.spawn((Behold, crate::ui::Taken, n, Pickable::IGNORE, crate::planet::StageScoped));
        }
        (None, Some((e, _))) => commands.entity(e).try_despawn(),
        _ => {}
    }
}

/// The run is over, and so is this.
fn curtain(mut commands: Commands, mut show: ResMut<Show>, mut blind: Query<&mut Visibility, With<Blind>>, there: Query<Entity, With<Behold>>) {
    *show = Show::default();
    there.iter().for_each(|e| commands.entity(e).try_despawn());
    for mut v in &mut blind {
        *v = Visibility::Hidden;
    }
}

/// How far the Earth's middle is past the sun's along its way, degrees: up to it, a long slow
/// crossing, and off.
fn past(age: f32) -> f32 {
    along(&[(0.0, -17.0), (TOUCH, -10.0), (4.4, -5.6), (FALLS.1, -4.3), (12.0, 0.2), (DIAMOND, 4.2), (20.8, 7.4), (24.0, 17.0)], age)
}

/// Every machine: where everything stands this frame.
#[allow(clippy::too_many_arguments)]
fn stage_the_sky(
    time: Res<Time<Real>>,
    event: Res<Event>,
    run: Res<RunState>,
    phase: Res<RunPhase>,
    planet: Res<CurrentPlanet>,
    save: Res<crate::save::MetaSave>,
    local: Query<&Player, With<LocalPlayer>>,
    cam: Query<&Transform, With<PlayerRig>>,
    mut show: ResMut<Show>,
    mut last: Local<(f32, f32)>,
) {
    let on = event.on(EventKind::Eclipse).filter(|_| planet.kind == PlanetKind::Moon && *phase != RunPhase::Dead);
    let (Some(on), Some(me)) = (on, local.iter().next()) else {
        if show.on <= 0.0 {
            return;
        }
        // cut short (he is dead, or somewhere else): it all goes back, but not in one frame
        let k = (last.1 - time.delta_secs() / 1.2).max(0.0);
        last.1 = k;
        let up = local.iter().next().map_or(Vec3::Y, |p| p.dir);
        let (age, seed) = (last.0, show.seed.unwrap_or(0));
        *show = if k > 0.0 { stand(&show, age, k, seed, &run, up, None) } else { Show::default() };
        show.front = None;
        return;
    };
    let ahead = cam.single().map_or(me.facing, |c| c.forward().as_vec3());
    let mut s = stand(&show, on.age, 1.0, on.seed, &run, me.dir, Some(ahead));
    let a = &save.accessibility;
    if a.flash_reduction || a.photosensitive {
        // no bead goes off in anybody's face: it comes up like a lamp
        s.diamond *= 0.45;
    }
    (last.0, last.1) = (on.age, 1.0);
    *show = s;
}

/// The stage at `age`, `k` of the way into being one, over somebody standing at `up`. `ahead` is
/// where he looks as it begins.
fn stand(was: &Show, age: f32, k: f32, seed: u32, run: &RunState, up: Vec3, ahead: Option<Vec3>) -> Show {
    let level = |v: Vec3| (v - up * v.dot(up)).try_normalize();
    let home = daynight::earth_dir();
    let az = if was.seed == Some(seed) {
        // carried along as he goes, so that it stays where it is for him
        level(was.az)
    } else {
        // in front of him, a little to the side that the Earth is on anyway
        ahead.and_then(level).map(|a| {
            let e = level(home).unwrap_or(a);
            let off = a.cross(e).dot(up).atan2(a.dot(e));
            let off = if off < 0.0 { off.clamp(-ASIDE.1, -ASIDE.0) } else { off.clamp(ASIDE.0, ASIDE.1) };
            Quat::from_axis_angle(up, off) * a
        })
    };
    let az = az.unwrap_or_else(|| sphere::tangent_frame(up).0);
    let right = az.cross(up).normalize();
    let toward = |rise: f32| (az * rise.cos() + up * rise.sin(), up * rise.cos() - az * rise.sin());

    // both come onto the stage while it is only a warning, and go off it when the light is back
    let real = daynight::drawn_sun(&Sun { shade: 0.0, ..Sun::of(run) }, up);
    let come = ramp(0.0, 2.7, age) * (1.0 - ramp(20.4, 24.0, age)) * k;
    let (there, high) = toward(HANGS);
    let (above, over) = toward(LIGHTS);
    let (glow, _) = toward(GLOWS);
    let slide = |a: Vec3, b: Vec3, k: f32| sphere::step_toward(a, b, a.angle_between(b) * k);
    let disc = slide(real, there, come);
    let light = slide(real, above, come);
    let o = past(age).to_radians();
    // (a little off the middle: nothing in the sky is ever dead centre)
    let path = (there + (right * WAY.x + high * WAY.y) * o + (high * WAY.x - right * WAY.y) * 0.010).normalize();
    let arrive = ramp(0.2, 2.3, age) * (1.0 - ramp(20.6, 24.0, age)) * k;
    let earth = slide(home, path, arrive);

    let cover = ramp(-10.0, -4.3, past(age)) * (1.0 - ramp(4.2, 9.0, past(age)));
    let dark = ramp(FALLS.0 + 0.15, FALLS.2, age) * (1.0 - ramp(DAWNS.0 + 0.1, DAWNS.1 + 0.2, age)) * k;
    let front = if age < FALLS.0 || age > DAWNS.1 + 0.3 {
        None
    } else if age < (FALLS.2 + DAWNS.0) * 0.5 {
        Some((-BLIND, along_the_way(age, FALLS.0, FALLS.2)))
    } else {
        Some((along_the_way(age, DAWNS.0, DAWNS.1), BLIND))
    };
    // once the shadow has everything there is no use in shining
    let shut = ramp(FALLS.2, FALLS.2 + 0.4, age) * (1.0 - ramp(DAWNS.0 - 0.25, DAWNS.0 - 0.05, age));
    // home's light turns round to face us, the short way
    let phase = (run.sun_phase + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    Show {
        on: k,
        disc,
        earth,
        light,
        swell: 1.0 + (SWELLS - 1.0) * arrive,
        turned: phase * (1.0 - arrive),
        lux: (1.0 - 0.38 * cover * k) * (1.0 - shut * k),
        dark,
        ring: ramp(4.7, 5.5, age) * (1.0 - ramp(DAWNS.0, 20.6, age)) * k,
        diamond: (0.55 * ramp(4.2, 4.9, age) * (1.0 - ramp(4.95, 5.45, age)) + ramp(DIAMOND, DIAMOND + 0.16, age) * (1.0 - ramp(DIAMOND + 0.45, 20.7, age))) * k,
        glow,
        front,
        across: right * WAY.x + over * WAY.y,
        az,
        seed: Some(seed),
    }
}

/// How far the shadow's edge has got, metres from the core along [`WAY`]: from beyond the left
/// end of the horizon to well past his right hand, over him two fifths of the way there.
fn along_the_way(age: f32, from: f32, to: f32) -> f32 {
    let t = ((age - from) / (to - from)).clamp(0.0, 1.0);
    -16.0 + 78.0 * (0.75 * t + 0.25 * t * t)
}

/// The blind goes past the sun, and the light on the Earth's side of the Moon with it.
#[allow(clippy::type_complexity)]
fn draw_the_blind(
    show: Res<Show>,
    mut blind: Query<(&mut Transform, &mut Visibility), With<Blind>>,
    mut earthlight: Query<(&mut DirectionalLight, &mut Transform), (With<daynight::EarthFill>, Without<Blind>)>,
    mut home: Local<Option<Color>>,
) {
    for (mut tf, mut vis) in &mut blind {
        let Some((near, far)) = show.front else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Inherited);
        // its straight edge at `near` or `far`, whichever is the one that is on the move
        let mid = if near <= -BLIND { far - BLIND * 0.5 } else { near + BLIND * 0.5 };
        tf.translation = show.light * BLIND_OUT + show.across * mid;
        // (a slab: `up` toward the sun, its straight edges across the way it goes)
        tf.rotation = sphere::frame_quat(show.light, show.across);
    }
    // The light the Earth throws on the Moon is only sunlight, and it has its back to the sun now.
    // What comes round it is what all its sunsets leave over: not much, and copper.
    if show.on > 0.0 || home.is_some() {
        for (mut l, mut tf) in &mut earthlight {
            let blue = *home.get_or_insert(l.color);
            let at = if show.on > 0.0 { show.earth.lerp(show.glow, show.dark).normalize_or(show.earth) } else { daynight::earth_dir() };
            l.illuminance = EARTHLIGHT_LUX * (1.0 - 0.9 * show.dark.max(show.ring)) + ECLIPSE_GLOW_LUX * show.dark * show.ring;
            l.color = Color::LinearRgba(blue.to_linear().mix(&LinearRgba::rgb(ECLIPSE_EMBER.x, ECLIPSE_EMBER.y, ECLIPSE_EMBER.z), show.dark));
            *tf = Transform::from_translation(at * 10.0).looking_at(Vec3::ZERO, sphere::tangent_frame(at).0);
        }
        if show.on <= 0.0 {
            *home = None;
        }
    }
}

// ─── self-check ─────────────────────────────────────────────────────────────

/// The warning comes first, the free hits come before the dark, the dark is dark, and by the end
/// it has all been given back. The stage is where he can see it, wherever he stands and wherever
/// the sun was.
pub fn self_check() -> Result<(), String> {
    let row = EventKind::Eclipse.row();
    let still = LOOK_UP.1 - LOOK_UP.0;
    if LOOK_UP.0 < row.warn || !(1.4..=1.8).contains(&still) || LOOK_UP.1 > FALLS.2 {
        return Err("eclipse: a second and a half of free hits, and then the dark".into());
    }
    if shade(LOOK_UP.0) > 0.0 || shade(FALLS.2) < 1.0 || shade(DIAMOND) < 1.0 || shade(row.secs) > 0.0 || spellbound(FALLS.2) {
        return Err("eclipse: the dark does not come when it should, or does not go".into());
    }
    let total = 5.8 * SWELLS - 2.4;
    if past(FALLS.1).abs() > total + 0.05 || past(12.0).abs() > 1.0 || past(DIAMOND).abs() > total + 0.05 || past(0.0).abs() < 5.8 + 2.4 {
        return Err("eclipse: the Earth is not in front of the sun while it is dark".into());
    }
    let mut run = RunState::new(crate::content::characters::SuitKind::Buzz, PlanetKind::Moon, 1, &crate::save::MetaSave::default());
    for i in 0..60u32 {
        let up = sphere::hash_dir(11, i);
        let ahead = sphere::hash_dir(12, i);
        run.sun_phase = i as f32 * 0.7;
        let mut was = Show::default();
        for n in 0..=240 {
            let age = n as f32 * 0.1;
            was = stand(&was, age, 1.0, i, &run, up, Some(ahead));
            if !(was.disc.is_normalized() && was.earth.is_normalized() && was.light.is_normalized()) {
                return Err(format!("eclipse: somebody at {up} has no sky at {age:.1} s"));
            }
            if (3.0..20.0).contains(&age) {
                let level = (ahead - up * ahead.dot(up)).normalize();
                let off = (was.disc - up * was.disc.dot(up)).normalize().angle_between(level);
                if !(ASIDE.0 - 0.01..=ASIDE.1 + 0.01).contains(&off) || (was.disc.dot(up).asin() - HANGS).abs() > 0.02 {
                    return Err(format!("eclipse: it is not where he looks ({off:.2} rad off at {age:.1} s)"));
                }
                if was.light.dot(up) < 0.25 {
                    return Err("eclipse: the light does not reach the ground".into());
                }
            }
        }
        let real = daynight::drawn_sun(&Sun::of(&run), up);
        // (a sun exactly underfoot has no way round to anywhere: it stays put, and nobody sees it)
        if was.disc.angle_between(real) > 0.01 || was.earth.angle_between(daynight::earth_dir()) > 0.01 || was.dark > 0.0 {
            return Err("eclipse: the sky is not put back".into());
        }
    }
    Ok(())
}
