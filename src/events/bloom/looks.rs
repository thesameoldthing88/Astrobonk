//! What there is to see of a spore bloom.
//!
//! Everything alive on this world glows by the same eight numbers ([`Life`]): the veins in the
//! ground, the light under the big hats (`ground.wgsl`), the gills and the caps themselves
//! (`scenery.wgsl`) and the small ones (`sprouts`). Each works out for itself how long ago the wave
//! came by where it stands. Ahead of the wave everything is alight, behind it everything is dark:
//! that is how it can be seen coming from the horizon, and how it can be seen that it will be back.
//!
//! The ground and the furniture work out the eight numbers for themselves as well, from the game's
//! clock and what they have been told of the bloom ([`Told`]). To give them the numbers every frame
//! would be to mix their paint every frame, and whenever paint is mixed the engine goes round to
//! everything that wears it, which on this world is nearly everything there is.

use super::{front, gone_by, sprouts, struck, BREATH, LAP, LAST};
use crate::bits::{Bit, Bits, Shape};
use crate::config::{SPORE_FUSE, SPORE_RADIUS};
use crate::events::{level, ramp, roll, Air, Beats, Event, EventKind, On};
use crate::fx::Shake;
use crate::gimmicks::SporeBurst;
use crate::ground::{GroundMaterial, Laid};
use crate::scenery::{SceneryMaterial, Tins};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player};
use crate::scenery::kit::rgb;
use crate::sphere;
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use bevy::shader::Shader;
use std::f32::consts::{PI, TAU};

/// What the three of them share, `life.wgsl`'s `Life`. All nought: there is no bloom.
#[derive(Clone, Copy, Default, PartialEq, Debug, ShaderType)]
pub struct Life {
    /// How bright whatever is alive is (1 = wide open); metres the wave has run, there and back in
    /// one count (less than nothing: it has not left); metres a second; metres to the far side.
    pub life: Vec4,
    /// Where it was set off; how far everything has opened, 0..1.
    pub from: Vec4,
}

/// What the paint of the ground and of the furniture is told of a bloom, `life.wgsl`'s `Bloom`: once
/// when it comes on, and once more when somebody has struck a cap. All nought: there is none.
#[derive(Clone, Copy, Default, PartialEq, Debug, ShaderType)]
pub struct Told {
    /// The game's clock when it came on (what a shader calls `globals.time`); seconds until everything
    /// is open; seconds of it in all; seconds of them that it takes to shut.
    pub span: Vec4,
    /// The clock when it was struck; seconds everything holds its breath (none: nobody has struck);
    /// seconds the wave takes, there and back; seconds the last of it takes.
    pub struck: Vec4,
    /// Where; metres from there to the far side.
    pub from: Vec4,
}

impl Told {
    fn of(on: &On, r: f32, now: f32) -> Self {
        let (row, blow) = (on.row(), struck(on));
        let from = on.cue.map_or(on.at, |c| c.0);
        Self {
            span: Vec4::new(now - on.age, row.warn, on.secs(), row.out),
            struck: Vec4::new(blow.map_or(0.0, |(_, since)| now - since), if blow.is_some() { BREATH } else { 0.0 }, LAP, LAST),
            from: from.extend(PI * r),
        }
    }

    /// The same bloom, to a fiftieth of a second. (Two clocks taken from each other are never twice
    /// quite the same; and a joiner's is put right now and then.)
    fn same(&self, o: &Self) -> bool {
        let near = |a: Vec4, b: Vec4| (a - b).abs().max_element() < 0.02;
        near(self.span, o.span) && near(self.struck, o.struck) && near(self.from, o.from)
    }
}

/// (Not one to draw with: the other three import it.)
const LIFE: Handle<Shader> = uuid_handle!("5b1c0a7e-0b0e-4a57-9c1d-a57b0b0a0013");

/// The same, for whoever asks.
#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub struct Alight(pub Life);

/// Rows of the fence along the front (an even number: it has a pale at either end).
const PALES: u32 = 96;

/// The colours of it: the front, and what it leaves on the air. (Not the danger colour, which is for
/// the rings and the clouds; and not cream, which would be his.)
fn rose() -> Vec3 {
    rgb(0xFF8AD0)
}
fn heart() -> Vec3 {
    rgb(0xFFE9F4) * 1.5
}

pub fn register(app: &mut App) {
    crate::toon::our_shader(app, &LIFE, "life.wgsl", include_str!("../../life.wgsl"));
    crate::toon::our_shader(app, &sprouts::SHADER, "bloom.wgsl", include_str!("../../bloom.wgsl"));
    app.add_plugins(MaterialPlugin::<sprouts::SproutMaterial>::default())
        .init_resource::<sprouts::Tin>()
        .init_resource::<Alight>()
        .add_systems(Update, (sprouts::sow, light_up.after(super::super::tick), show_the_meadow).chain())
        .add_systems(
            Update,
            what_flies
                .after(crate::bits::step)
                .after(crate::gimmicks::spore_clock)
                .before(crate::bits::paint)
                .run_if(in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>)),
        );
}

/// The eight numbers. **`life.wgsl` says this again, line for line (`life_now`)**: whoever changes
/// one of them changes the other.
fn life_of(on: &On, r: f32) -> Life {
    let row = on.row();
    let opened = ((on.age - 0.05) / (row.warn - 0.1)).clamp(0.0, 1.0) * (on.left() / (row.out - 0.3)).clamp(0.0, 1.0);
    // it comes on, and then it breathes
    let mut light = ramp(0.2, row.warn, on.age) * (1.0 + 0.09 * (on.age * 2.1).sin());
    let mut ran = -1.0;
    let speed = TAU * r / LAP;
    if let Some((_, since)) = struck(on) {
        // ...in, and holds it; and lets it out...
        light *= 1.0 - 0.78 * ramp(0.0, 0.42, since) + 1.23 * ramp(BREATH - 0.25, BREATH, since) - 0.45 * ramp(BREATH, BREATH + 1.0, since);
        let home = since - BREATH - LAP;
        if home >= 0.0 {
            // ...and when it has been round, everything lets go of what is left, wherever it stands
            light = last_light(home);
        } else if since >= BREATH {
            ran = (since - BREATH) * speed;
        }
    }
    let from = on.cue.map_or(on.at, |c| c.0);
    Life { life: Vec4::new(light, ran, speed, PI * r), from: from.extend(opened) }
}

/// The last of it: the whole world at once, `home` seconds after the wave got there.
fn last_light(home: f32) -> f32 {
    0.10 + 1.30 * ramp(0.0, 0.22, home) - 1.40 * ramp(0.45, LAST, home)
}

/// The light of it, on everything: they drink the daylight, whatever there is of it here, and what
/// is left is a rose-coloured dusk by their own light, which goes when the wave has gone by.
pub fn air(on: &On, r: f32) -> Air {
    let l = life_of(on, r);
    let drunk = l.from.w;
    let gone = |since: f32| if since < BREATH + LAP { 0.75 * ramp(BREATH + 0.4, BREATH + 3.0, since) } else { 0.0 };
    let much = l.life.x.min(1.3) * drunk * struck(on).map_or(1.0, |(_, since)| 1.0 - gone(since));
    Air {
        sun: 1.0 - 0.66 * drunk,
        light: 1.0 - 0.18 * drunk + 0.42 * much,
        tint: Vec3::new(1.0, 0.42, 0.86),
        share: 0.42 * much,
        veil: Vec3::new(0.60, 0.16, 0.50).extend(0.34 * much),
        shut: 0.0,
    }
}

/// The small ones, who have nobody else's paint and are few pieces, get their numbers every frame
/// (there are a hundred thousand corners to them, and each would have to work it out). The rest are
/// only told when there is something to tell.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn light_up(
    time: Res<Time>,
    event: Res<Event>,
    planet: Option<Res<CurrentPlanet>>,
    mut alight: ResMut<Alight>,
    mut told: Local<Told>,
    (tin, laid, shelf): (Res<sprouts::Tin>, Res<Laid>, Res<Tins>),
    (mut small, mut ground, mut furniture): (ResMut<Assets<sprouts::SproutMaterial>>, ResMut<Assets<GroundMaterial>>, ResMut<Assets<SceneryMaterial>>),
) {
    let (life, tell) = event.on(EventKind::Bloom).zip(planet).map_or(default(), |(on, planet)| (life_of(on, planet.radius), Told::of(on, planet.radius, time.elapsed_secs_wrapped())));
    if alight.set_if_neq(Alight(life)) {
        if let Some(m) = small.get_mut(&tin.0) {
            m.bloom = life;
        }
    }
    let world = EventKind::Bloom.row().world;
    // (whoever comes into a bloom from elsewhere may be here before the ground is)
    let Some(floor) = laid.paint(world).filter(|_| !told.same(&tell)) else { return };
    *told = tell;
    if let Some(m) = ground.get_mut(floor) {
        m.extension.ground.bloom = tell;
    }
    for h in shelf.of(world) {
        if let Some(m) = furniture.get_mut(h) {
            m.extension.scenery.bloom = tell;
        }
    }
}

fn show_the_meadow(alight: Res<Alight>, mut q: Query<&mut Visibility, With<sprouts::Meadow>>) {
    let want = if alight.0.from.w > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
    for mut vis in &mut q {
        vis.set_if_neq(want);
    }
}

/// Seeds: what hangs over a field of them while they wait, what the wave throws up as it comes
/// through, and what each of the big ones was full of.
#[allow(clippy::too_many_arguments)]
fn what_flies(
    time: Res<Time>,
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    me: Query<&Player, With<LocalPlayer>>,
    bursts: Query<&SporeBurst>,
    mut bits: ResMut<Bits>,
    mut shake: ResMut<Shake>,
    mut beats: Local<Beats>,
    mut owed: Local<(f32, f32, u32)>,
) {
    let Some(on) = event.on(EventKind::Bloom) else { return };
    let Some(me) = me.iter().next() else { return };
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    beats.look(on);
    let (r, at) = (planet.radius, me.dir);
    let (b, (motes, sparks, n)) = (&mut *bits, &mut *owed);
    let mut dice = |what: u32| {
        *n = n.wrapping_add(1);
        roll(on.seed, *n, what)
    };
    let (t, side) = sphere::tangent_frame(at);

    // ---- they hang there
    let life = life_of(on, r);
    let dark = gone_by(on, at, r).is_some_and(|s| s < 3.0);
    *motes += if dark { 0.0 } else { 26.0 * life.life.x.min(1.0) * dt };
    while *motes >= 1.0 {
        *motes -= 1.0;
        let way = dice(0) * TAU;
        let dir = sphere::offset_dir(at, t * way.cos() + side * way.sin(), 2.0 + 17.0 * dice(1).sqrt(), r);
        let size = 0.035 + 0.035 * dice(2);
        let drift = (t * (dice(3) - 0.5) + side * (dice(4) - 0.5)) * 0.5;
        b.add(Bit::new(Shape::Puff, planet.surface_point(dir) + dir * (0.2 + 0.9 * dice(5)), dir, size, 2.8, if dice(6) > 0.4 { rose() } else { heart() }).vel(dir * (0.45 + 0.4 * dice(7)) + drift).filler());
    }

    // ---- the wave, where it can be seen from here
    let Some((from, since)) = struck(on) else { return };
    if let Some((far, home)) = front(since, r) {
        let mine = sphere::arc_dist(from, at, r);
        let gap = mine - far;
        let round = r * (far / r).sin();
        if gap.abs() < 34.0 && round > 1.0 {
            *sparks += 110.0 * dt;
            let mid = level(at, from).try_normalize().unwrap_or(sphere::tangent_frame(from).0);
            let wide = (26.0 / round).min(PI);
            let along_ = if home { -1.0 } else { 1.0 };
            while *sparks >= 1.0 {
                *sparks -= 1.0;
                let off = (dice(8) * 2.0 - 1.0) * wide;
                let way = Quat::from_axis_angle(from, off) * mid;
                let dir = sphere::offset_dir(from, way, far, r);
                let on_ = level(from, dir) * -along_;
                let pos = planet.surface_point(dir) + dir * 0.12;
                let up = 2.5 + 5.5 * dice(9) * dice(10);
                if dice(11) < 0.22 {
                    b.add(Bit::new(Shape::Puff, pos, dir, 0.14 + 0.16 * dice(12), 0.55, rose()).vel(dir * up * 0.35 + on_ * 4.0).drag(2.5).filler());
                } else {
                    b.add(Bit::new(Shape::Spark, pos, dir, 0.10 + 0.07 * dice(12), 0.5 + 0.35 * dice(13), heart()).to(rose()).vel(dir * up + on_ * (3.0 + 5.0 * dice(14))).falls(7.0).drag(0.8).filler());
                }
            }
            // and it stands up: a fence of little flames, so that it can be seen coming before the
            // ground it is on can
            let leap = if b.calm { 0 } else { (time.elapsed_secs() * 15.0) as u32 % 64 };
            let wide = (36.0 / round).min(PI);
            for (tall, col, solid, own) in [(1.7, rose() * 1.1, 0.50, 0u32), (0.80, heart(), 0.85, 1)] {
                b.pane((0..=PALES).map(|i| {
                    // (torn, not cut out with scissors: no two of them the same width or height)
                    let die = |what: u32| roll(on.seed, i * 2 + own, what);
                    let u = ((i as f32 + 0.8 * (die(28) - 0.5)) / PALES as f32).clamp(0.0, 1.0);
                    let way = Quat::from_axis_angle(from, (u * 2.0 - 1.0) * wide) * mid;
                    let dir = sphere::offset_dir(from, way, far, r);
                    let foot = planet.surface_point(dir);
                    let point = if i % 2 == 0 { 0.30 + 1.25 * die(30 + leap) * die(29) } else { 0.08 + 0.26 * die(27) };
                    // (it leans the way it came from, and is lowest where it ends)
                    let tip = tall * point * (u * PI).sin().max(0.0).powf(0.4);
                    let back = level(from, dir) * along_ * 0.45 * tip;
                    [(foot - dir * 0.1, col, solid), (foot + dir * tip + back, col, solid)]
                }));
            }
        } else {
            *sparks = 0.0;
        }
    }
    // it goes by under him
    if gone_by(on, at, r).is_some_and(|s| s < dt) {
        let pos = planet.surface_point(at);
        b.ring(pos + at * 0.12, at, 2.4, 0.34, 0.07, rose());
        shake.add(0.12);
    }
    // where it began, and where it ends
    for (when, big) in [(BREATH, 1.0), (BREATH + LAP, 1.35)] {
        if beats.passed(on.age - since + when) {
            let pos = planet.surface_point(from);
            b.ring(pos + from * 0.15, from, 9.0 * big, 0.60, 0.13, heart());
            b.ring(pos + from * 0.15, from, 5.5 * big, 0.45, 0.10, rose());
            let (ft, fb) = sphere::tangent_frame(from);
            for _ in 0..(46.0 * big) as u32 {
                let (way, out) = (dice(15) * TAU, dice(16));
                let aside = (ft * way.cos() + fb * way.sin()) * (1.0 + 5.5 * out);
                let up = 9.0 + 12.0 * dice(17) * (1.2 - out);
                b.add(Bit::new(Shape::Star, pos + from * 0.6, from, 0.16 + 0.22 * dice(18), 1.5 + 0.9 * dice(19), heart()).to(rose()).vel(from * up + aside).falls(9.0).spin(way, 5.0));
            }
            shake.add(0.45 * (1.0 - sphere::arc_dist(from, at, r) / 45.0).max(0.0));
        }
    }
    // Home. What light they have left goes up, all over the world at the same moment, and takes its
    // time about it. (By now the ground is dark, and nothing else is in the sky.)
    let last = since - BREATH - LAP;
    if (0.0..1.3).contains(&last) {
        *sparks += 215.0 * dt;
        while *sparks >= 1.0 {
            *sparks -= 1.0;
            // (the further off the bigger: one on the horizon has to be seen at all, and one beside the
            // lens must not be the moon)
            let (way, off) = (dice(40) * TAU, 5.0 + 37.0 * dice(41).sqrt());
            let dir = sphere::offset_dir(at, t * way.cos() + side * way.sin(), off, r);
            let drift = (t * (dice(42) - 0.5) + side * (dice(43) - 0.5)) * 1.1;
            let (size, up) = ((0.05 + 0.0100 * off) * (0.6 + 0.7 * dice(44)), 1.6 + 3.2 * dice(46));
            // (sparks, which are light, and at this pace no streaks but petals. A puff would be as dark
            // as the evening)
            let hot = if dice(47) > 0.4 { heart() * 1.15 } else { rose() * 1.35 };
            b.add(Bit::new(Shape::Spark, planet.surface_point(dir) + dir * 0.4, dir, size, 4.2 + 1.8 * dice(48), hot).to(rose() * 1.2).vel(dir * up + drift).drag(0.10).filler());
        }
    }
    // the big ones between
    for s in bursts.iter().filter(|s| s.age >= SPORE_FUSE && s.age < SPORE_FUSE + dt) {
        if sphere::arc_dist(s.dir, at, r) > 48.0 {
            continue;
        }
        let pos = planet.surface_point(s.dir);
        b.ring(pos + s.dir * 0.15, s.dir, SPORE_RADIUS * 1.25, 0.42, 0.09, heart());
        let (ft, fb) = sphere::tangent_frame(s.dir);
        for _ in 0..16 {
            let way = dice(20) * TAU;
            let aside = (ft * way.cos() + fb * way.sin()) * (2.0 + 5.0 * dice(21));
            b.add(Bit::new(Shape::Star, pos + s.dir * 0.8, s.dir, 0.13 + 0.14 * dice(22), 0.8 + 0.5 * dice(23), heart()).to(rose()).vel(s.dir * (5.0 + 7.0 * dice(24)) + aside).falls(11.0).spin(way, 6.0).filler());
        }
        shake.add(0.20 * (1.0 - sphere::arc_dist(s.dir, at, r) / 30.0).max(0.0));
    }
}
