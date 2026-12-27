//! `--headless 1 --feel [--planet P]`: what the controls do, in numbers.
//!
//! Nobody can review "it feels stiff", so this drives the real `player_input` and
//! `player_physics` through the moves a hand makes (go, stop, turn round, tap, hold, slide)
//! on the flattest ground the world has, at 30, 60 and 144 frames a second, and prints what
//! came out. It fails when a number leaves the range it was tuned to, or when the same
//! press does something different at a different frame rate. Then it laps the world: at a
//! run, on the shell, and the way someone good at it would, who has to be clearly faster.
//!
//! The ranges are the Moon's. A world that pulls less (`gait`) has them stretched by as much as
//! it pulls less, and one with something else to stand on has a few rows for that as well.

use crate::config::*;
use crate::content::characters::SuitKind;
use crate::content::planets::PlanetKind;
use crate::gait::Footing;
use crate::planet::CurrentPlanet;
use crate::player::{InputIntent, LocalPlayer, Player};
use crate::run::PlayerState;
use crate::sphere;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

/// The keys, this frame.
#[derive(Clone, Copy, Default)]
struct Keys {
    /// x right, y forward.
    wish: Vec2,
    jump: bool,
    slide: bool,
}

struct Lab {
    app: App,
    body: Entity,
    dt: f32,
    fwd: Vec3,
    up: Vec3,
    before: Keys,
}

/// What a frame left behind.
#[derive(Clone, Copy)]
struct Now {
    dir: Vec3,
    /// Along the way we first faced, and in all.
    along: f32,
    speed: f32,
    height: f32,
    vel_r: f32,
    grounded: bool,
    launches: u32,
}

const GO: Keys = Keys { wish: Vec2::Y, jump: false, slide: false };

impl Lab {
    /// On ordinary ground, where the world has any.
    fn new(kind: PlanetKind, dt: f32) -> Self {
        Self::on(kind, dt, &Footing::FIRM)
    }

    fn on(kind: PlanetKind, dt: f32, footing: &Footing) -> Self {
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(dt)))
            .insert_resource(CurrentPlanet::from_kind(kind))
            .init_resource::<crate::planet::PropColliders>()
            .insert_resource(crate::run::RunState::new(SuitKind::Buzz, kind, &crate::save::MetaSave::default()))
            .init_resource::<crate::techs::GrindLines>()
            .init_resource::<crate::gimmicks::WorldFlora>()
            .init_resource::<crate::items::ItemTelemetry>()
            .init_resource::<crate::gimmicks::GimmickTelemetry>()
            .add_message::<crate::messages::SfxMsg>()
            .add_systems(Update, (crate::player::player_input, crate::player::player_physics).chain());
        let (up, fwd) = flattest(app.world().resource::<CurrentPlanet>(), footing);
        let sheet = PlayerState::new(SuitKind::Buzz, &crate::save::MetaSave::default());
        let body = app
            .world_mut()
            .spawn((
                Player::standing(up, fwd),
                sheet,
                crate::items::ItemProcs::default(),
                crate::techs::MoveTech::default(),
                InputIntent::default(),
                Transform::default(),
                LocalPlayer,
            ))
            .id();
        let mut lab = Self { app, body, dt, fwd, up, before: Keys::default() };
        lab.hold(Keys::default(), 0.3);
        lab
    }

    fn step(&mut self, k: Keys) -> Now {
        let right = self.fwd.cross(self.up);
        let wish = (right * k.wish.x + self.fwd * k.wish.y).normalize_or_zero();
        if let Some(mut i) = self.app.world_mut().get_mut::<InputIntent>(self.body) {
            *i = InputIntent {
                wish,
                forward: self.fwd,
                jump: k.jump && !self.before.jump,
                jump_held: k.jump,
                slide: k.slide && !self.before.slide,
                slide_held: k.slide,
                ..default()
            };
        }
        self.before = k;
        self.app.update();
        let Some(p) = self.app.world().get::<Player>(self.body) else { unreachable!("the body is ours") };
        // carry the camera's forward over the ground, as the camera does
        self.fwd = Quat::from_rotation_arc(self.up, p.dir) * self.fwd;
        self.up = p.dir;
        self.fwd = (self.fwd - self.up * self.fwd.dot(self.up)).normalize();
        Now {
            dir: p.dir,
            along: p.vel_t.dot(self.fwd),
            speed: p.vel_t.length(),
            height: p.height,
            vel_r: p.vel_r,
            grounded: p.grounded,
            launches: p.launches,
        }
    }

    fn hold(&mut self, k: Keys, secs: f32) -> Now {
        let n = (secs / self.dt).round().max(1.0) as usize;
        let mut last = self.step(k);
        for _ in 1..n {
            last = self.step(k);
        }
        last
    }

    /// Hold `k` until `done`, and say how long that took.
    fn until(&mut self, k: Keys, limit: f32, mut done: impl FnMut(&Now) -> bool) -> (f32, Now) {
        let mut t = 0.0;
        loop {
            let n = self.step(k);
            t += self.dt;
            if done(&n) || t > limit {
                return (t, n);
            }
        }
    }

    fn radius(&self) -> f32 {
        self.app.world().resource::<CurrentPlanet>().radius
    }

    /// Jump, with the key down for `press` seconds: (peak height, airtime, ground covered).
    fn jump(&mut self, wish: Vec2, press: f32) -> (f32, f32, f32) {
        let from = self.up;
        let (mut peak, mut t) = (0.0f32, 0.0);
        loop {
            let n = self.step(Keys { wish, jump: t < press, slide: false });
            t += self.dt;
            peak = peak.max(n.height);
            if (n.grounded && t > 0.1) || t > 6.0 {
                return (peak, t, sphere::arc_dist(from, self.up, self.radius()));
            }
        }
    }
}

/// The start of the flattest 30 metres on the world, and the way they run: with that underfoot
/// all along, if the world has 30 metres of it.
fn flattest(planet: &CurrentPlanet, footing: &Footing) -> (Vec3, Vec3) {
    let gait = planet.kind.def().gait;
    let mut best = (f32::MAX, Vec3::Y, Vec3::X);
    for d in sphere::fib_sphere(700) {
        let (a, b) = sphere::tangent_frame(d);
        for k in 0..6 {
            let th = k as f32 / 6.0 * std::f32::consts::TAU;
            let way = (a * th.cos() + b * th.sin()).normalize();
            let h0 = planet.surface(d);
            let rough = (0..=15)
                .map(|i| sphere::offset_dir(d, way, i as f32 * 2.0, planet.radius))
                .map(|at| (planet.surface(at) - h0).abs() + if gait.under(at) == *footing { 0.0 } else { 1.0 })
                .fold(0.0, f32::max);
            if rough < best.0 {
                best = (rough, d, way);
            }
        }
    }
    (best.1, best.2)
}

struct Row {
    name: &'static str,
    unit: &'static str,
    /// The range it was tuned to, and how far apart the frame rates may be.
    want: (f32, f32),
    spread: f32,
    got: Vec<f32>,
}

type Measured = (&'static str, &'static str, (f32, f32), f32, f32);

/// What there is to stand on that is not like the ground at home: a push, letting go, and a stop.
fn slippery(kind: PlanetKind, dt: f32, f: &Footing) -> Vec<Measured> {
    let run = PLAYER_RUN_SPEED;
    let mut out: Vec<Measured> = Vec::new();
    let mut lab = Lab::on(kind, dt, f);
    let v = lab.hold(GO, 1.0).speed;
    out.push(("on the ice: after pushing for a second", "m/s", (f.push * 0.85, f.push * 1.1), 0.3, v));
    let (up, v) = lab.until(GO, 4.0, |n| n.along > run);
    out.push(("  after that to a run", "s", (0.0, run / f.push), 0.1, up));
    out.push(("  left of it a second after letting go", "share", (0.4, 0.8), 0.05, lab.hold(Keys::default(), 1.0).speed / v.speed));
    let mut lab = Lab::on(kind, dt, f);
    lab.until(GO, 4.0, |n| n.along > run);
    let (stop, _) = lab.until(Keys { wish: Vec2::NEG_Y, ..default() }, 2.0, |n| n.along < 0.3);
    out.push(("  a hockey stop", "s", (0.12, 0.40), 0.05, stop));
    // what he has, he keeps: over a jump, and past a run, which on ground is all there is
    let mut lab = Lab::on(kind, dt, f);
    let (_, off) = lab.until(GO, 6.0, |n| n.along > run * 1.15);
    out.push(("  and past a run", "of a run", (1.1, f.top), 0.05, off.speed / run));
    lab.jump(Vec2::ZERO, 0.05);
    out.push(("  left of it after a hop", "share", (0.85, 1.02), 0.05, lab.hold(Keys::default(), 0.1).speed / off.speed));
    out
}

fn measure(kind: PlanetKind, dt: f32) -> Vec<Measured> {
    let run = PLAYER_RUN_SPEED;
    // how much less it pulls here, standing and at a run (speed is lift)
    let (g, r) = (kind.def().gait.gravity, kind.def().radius);
    let light = PLAYER_GRAVITY / g;
    let fast = light * ((1.0 - run * run / (64.0 * PLAYER_GRAVITY)) / (1.0 - run * run / (r * g))).max(1.0);
    let by = |(a, b): (f32, f32), k: f32| (a * k, b * k);
    let mut out: Vec<Measured> = Vec::new();
    let mut lab = Lab::new(kind, dt);
    let (go, _) = lab.until(GO, 2.0, |n| n.along > run * 0.9);
    out.push(("standing start to a run", "s", (0.06, 0.20), 0.04, go));
    lab.hold(GO, 0.4);
    let from = lab.up;
    let (stop, _) = lab.until(Keys::default(), 2.0, |n| n.speed < 0.3);
    out.push(("run to a stand", "s", (0.10, 0.30), 0.05, stop));
    out.push(("  skid", "m", (0.4, 1.5), 0.35, sphere::arc_dist(from, lab.up, lab.radius())));
    lab.hold(GO, 0.6);
    let (about, _) = lab.until(Keys { wish: Vec2::NEG_Y, ..default() }, 2.0, |n| n.along < -run * 0.9);
    out.push(("run to a run the other way", "s", (0.10, 0.34), 0.05, about));

    let mut lab = Lab::new(kind, dt);
    let (tap, tap_t, _) = lab.jump(Vec2::ZERO, 0.05);
    lab.hold(Keys::default(), 0.2);
    let (full, full_t, _) = lab.jump(Vec2::ZERO, 9.0);
    out.push(("a tapped jump", "m", by((0.7, 2.0), light), 0.35 * light, tap));
    out.push(("  in the air", "s", by((0.35, 0.80), light), 0.08 * light, tap_t));
    out.push(("a held jump", "m", by((2.6, 4.2), light), 0.25 * light, full));
    out.push(("  in the air", "s", by((0.85, 1.35), light), 0.08 * light, full_t));
    let mut lab = Lab::new(kind, dt);
    lab.hold(GO, 0.6);
    let (_, _, far) = lab.jump(Vec2::Y, 9.0);
    out.push(("a running jump covers", "m", by((7.0, 13.0), fast), 0.9 * fast, far));

    // pressed a moment too soon, it still jumps the instant he lands
    let mut lab = Lab::new(kind, dt);
    lab.step(Keys { jump: true, ..default() });
    lab.hold(Keys { jump: true, ..default() }, 0.2);
    lab.until(Keys::default(), 3.0, |n| n.vel_r < 0.0 && n.height < -n.vel_r * 0.08);
    let (wait, n) = lab.until(Keys { jump: true, ..default() }, 1.0, |n| n.vel_r > 1.0);
    out.push(("an early press waits, then jumps", "s", (0.0, 0.16), 0.08, if n.vel_r > 1.0 { wait } else { 9.0 }));

    // the shell: a kick, then a long coast while the key is held
    let mut lab = Lab::new(kind, dt);
    lab.hold(GO, 0.6);
    let shell = Keys { slide: true, ..GO };
    let from = lab.up;
    out.push(("slide: speed after the kick", "x run", (1.5, 1.75), 0.08, lab.hold(shell, 0.3).speed / run));
    out.push(("  after a second", "x run", (1.25, 1.75), 0.10, lab.hold(shell, 0.7).speed / run));
    out.push(("  after two", "x run", (0.85, 1.6), 0.12, lab.hold(shell, 1.0).speed / run));
    out.push(("  covers in two seconds", "m", (18.0, 32.0), 1.2, sphere::arc_dist(from, lab.up, lab.radius())));
    out
}

/// Once round the world with a hand on the keys: what `hand` presses, given the seconds since
/// the lap began and the last frame. (seconds, times the ground let go, share of the lap in
/// the air, highest, mean and top speed)
fn lap(kind: PlanetKind, mut hand: impl FnMut(f32, &Now) -> Keys) -> (f32, u32, f32, f32, f32, f32) {
    let mut lab = Lab::new(kind, 1.0 / 60.0);
    let around = std::f32::consts::TAU * lab.radius();
    let (mut t, mut gone, mut air, mut top, mut fast) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut last = lab.up;
    let mut n = lab.step(GO);
    while gone < around && t < 180.0 {
        n = lab.step(hand(t, &n));
        t += lab.dt;
        gone += sphere::arc_dist(last, n.dir, lab.radius());
        last = n.dir;
        air += if n.grounded { 0.0 } else { lab.dt };
        top = top.max(n.height);
        fast = fast.max(n.speed);
    }
    (t, n.launches, air / t, top, gone / t, fast)
}

/// Print it all; false when something left its range.
pub fn run(kind: PlanetKind) -> bool {
    let rates = [30.0f32, 60.0, 144.0];
    let mut rows: Vec<Row> = Vec::new();
    for hz in rates {
        let gait = kind.def().gait;
        let other = std::iter::once(gait.ground).chain(gait.patch.map(|p| p.0)).find(|f| *f != Footing::FIRM);
        let mut all = measure(kind, 1.0 / hz);
        all.extend(other.map(|f| slippery(kind, 1.0 / hz, &f)).unwrap_or_default());
        for (i, (name, unit, want, spread, got)) in all.into_iter().enumerate() {
            match rows.get_mut(i) {
                Some(r) => r.got.push(got),
                None => rows.push(Row { name, unit, want, spread, got: vec![got] }),
            }
        }
    }
    let mut ok = true;
    println!("{:<40}{:>9}{:>9}{:>9}   tuned to", "FEEL", "30 fps", "60 fps", "144 fps");
    for r in &rows {
        let (lo, hi) = r.got.iter().fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        // (a frame's worth of slack on the clock at 30 fps)
        let bad = lo < r.want.0 || hi > r.want.1 || hi - lo > r.spread;
        ok &= !bad;
        let cells: String = r.got.iter().map(|x| format!("{x:>9.2}")).collect();
        println!("{:<40}{cells}   {:.2}..{:.2} {}{}", r.name, r.want.0, r.want.1, r.unit, if bad { "   <-- OUT" } else { "" });
    }
    let tell = |name: &str, (t, launches, air, top, mean, fast): (f32, u32, f32, f32, f32, f32)| {
        println!("{name:<24}{t:>4.0} s, thrown {launches} times, {:.0}% of it in the air, {top:.1} m up at most, {mean:.1} m/s (top {fast:.1})", air * 100.0);
        t
    };
    let plain = tell("a lap at a run", lap(kind, |_, _| GO));
    tell("  key held on the shell", lap(kind, |_, _| Keys { slide: true, ..GO }));
    // slide, jump out of it while it is still fast, come down on the shell again
    let mut kicked = 0.0f32;
    let good = tell(
        "  by someone good",
        lap(kind, move |t, n| {
            let since = t - kicked;
            if n.grounded && since > SLIDE_COOLDOWN + 0.05 {
                kicked = t;
                return GO; // let go for a frame, so the next press is a press
            }
            Keys { slide: since < 0.45 || since > SLIDE_COOLDOWN - 0.2, jump: (0.45..1.0).contains(&since), ..GO }
        }),
    );
    if good > plain * 0.82 {
        println!("  <-- sliding well is barely faster than running");
        ok = false;
    }
    println!("{}", if ok { "FEEL OK" } else { "FEEL FAIL" });
    ok
}
