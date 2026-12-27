//! THE TURTLE: who all of this is for.
//!
//! He is seen on a bad television, from a very long way away: a tank on a kitchen counter, at
//! night, one lamp on. He looks round, slowly. He walks up to the glass, five or six steps,
//! and he takes his time over every one of them. Now and then he bumps it with his head. Then
//! the picture goes.
//!
//! **What his name is, is the game's secret.** It is not written anywhere a player can see it:
//! not on the set, not in a caption, not in a credit. The tag has tape over it.
//!
//! To have him somewhere:
//! - [`tube::television`] puts the whole set into any screen, as wide as you like. Its `clear`
//!   is how good the picture is: about a half on the title, more for every piece of the ship
//!   that comes home, 1 a window. [`tube::Tube`] is the picture alone, for any node.
//!   While there is one on a screen there is a kitchen ([`keep_house`]), and otherwise not.
//! - [`Art::turtle`] puts HIM anywhere, off the television: at Home, one day. He breathes and
//!   blinks by himself; [`Turtle`] is what to ask him for the rest.
//! - [`stride`] is him walking, as plain shapes, for whoever has to do without a graphics card
//!   (`ui/dark.rs`, while everybody waits for one).
//! - [`Knock`] goes out whenever his head meets the glass.
//!
//! Somebody will tap on the glass. He puts up with it, up to a point.
//!
//! Presentation only: not registered in `headless.rs`.

pub mod body;
pub mod tank;
pub mod tube;

use crate::meshkit::MeshData;
use crate::scenery::kit::Dice;
use crate::sets::{self, lumens, OnSet, OwnLook, TANK};
use bevy::camera::visibility::RenderLayers;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::view::Hdr;
use std::collections::VecDeque;
use std::f32::consts::PI;

pub struct TurtlePlugin;

impl Plugin for TurtlePlugin {
    fn build(&self, app: &mut App) {
        tube::plug_in(app);
        app.init_resource::<Art>()
            .init_resource::<TankCam>()
            .add_message::<Knock>()
            .add_systems(Update, (keep_house, tap, live, animate, knocks).chain());
    }
}

/// His head has just met the glass.
#[derive(Message, Clone, Copy)]
pub struct Knock {
    /// He is about to do it once more: the second is only to make sure.
    pub again: bool,
}

/// The camera on the counter, and how its signal is doing at the moment.
#[derive(Resource)]
pub struct TankCam {
    pub picture: Handle<Image>,
    /// Somebody has just bumped the glass (1), and it is settling (to 0).
    pub jolt: f32,
    /// Nobody can see anything (1).
    pub lost: f32,
    /// There was a finger on it, a moment ago.
    tapped: bool,
    /// `--visit`: how long a frame is said to be, whatever it was.
    pace: Option<f32>,
}

/// How well the set picks him up. Every world that is behind him is one less in the way.
pub fn signal(save: &crate::save::MetaSave) -> f32 {
    (0.46 + 0.09 * save.counters.worlds_behind() as f32).min(0.9)
}

impl TankCam {
    /// A long frame is a hitch, not a leap.
    fn dt(&self, time: &Time<Real>) -> f32 {
        self.pace.unwrap_or(time.delta_secs().min(0.1))
    }
}

/// `--visit`: let him get on with it for so many seconds, now.
pub fn skip(world: &mut World, secs: f32) {
    const DT: f32 = 0.04;
    world.resource_mut::<TankCam>().pace = Some(DT);
    for _ in 0..(secs / DT) as u32 {
        let _ = world.run_system_cached(live);
        let _ = world.run_system_cached(animate);
    }
    world.resource_mut::<TankCam>().pace = None;
}

/// The picture is no sharper than the set it is shown on.
const PICTURE: (u32, u32) = (432, 324);
/// Out of everybody's way.
const STAGE: Vec3 = Vec3::new(0.0, -3000.0, 0.0);

impl FromWorld for TankCam {
    fn from_world(world: &mut World) -> Self {
        Self { picture: sets::screen(&mut world.resource_mut::<Assets<Image>>(), PICTURE.0, PICTURE.1), jolt: 0.0, lost: 1.0, tapped: false, pace: None }
    }
}

// ------------------------------------------------------------------ him

/// What he is made of, made once.
#[derive(Resource)]
pub struct Art {
    shell: Handle<Mesh>,
    neck: Handle<Mesh>,
    head: Handle<Mesh>,
    eyes: Handle<Mesh>,
    lid: Handle<Mesh>,
    legs: [Handle<Mesh>; 4],
    kitchen: (Handle<Mesh>, Handle<Mesh>),
    paint: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
}

/// Front left, front right, and the same behind.
const LEGS: [(f32, bool); 4] = [(1.0, false), (-1.0, false), (1.0, true), (-1.0, true)];

impl FromWorld for Art {
    fn from_world(world: &mut World) -> Self {
        let set = tank::kitchen();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut add = |m: MeshData| meshes.add(crate::scenery::mesh(m));
        let (shell, neck, head, eyes, lid) = (add(body::shell()), add(body::neck()), add(body::head()), add(body::eyes()), add(body::lid()));
        let legs = LEGS.map(|(side, hind)| add(body::leg(side, hind)));
        let kitchen = (add(set.paint), add(set.glow));
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let (paint, glow) = (crate::milo::paint(&mut materials), crate::milo::glow(&mut materials));
        Self { shell, neck, head, eyes, lid, legs, kitchen, paint, glow }
    }
}

/// Ask him things. He gets round to them.
#[derive(Component)]
pub struct Turtle {
    /// Where he looks: radians to his left, radians up.
    pub look: Vec2,
    /// How far out his neck is: -1 all in, 0 at ease, 1 as far as it goes.
    pub reach: f32,
    /// How open his eyes are (his left, his right): 0 shut, 1 as he likes them, 1.6 all the way.
    pub lids: [f32; 2],
    /// Head to one side, radians.
    pub tilt: f32,
    /// Nothing he does is quick, but a bump is quicker than the rest.
    pub haste: f32,
    walk: Option<Walk>,
    /// Whoever sees to it himself where he is says how many steps he has taken: only his feet are
    /// moved then (`garden::him`).
    pub steps: Option<f32>,
    /// Where his beak is, in the frame he stands in, for whatever he has in it.
    pub mouth: Transform,
    now: ([f32; 6], [f32; 6]),
    blink: Blink,
    breath: f32,
    dice: Dice,
}

struct Blink {
    next: f32,
    at: f32,
    long: f32,
}

/// Somewhere he is going, and how far he has got (in steps).
struct Walk {
    from: (Vec3, f32),
    to: (Vec3, f32),
    steps: u32,
    at: f32,
}

/// Seconds a step takes.
const STEP: f32 = 0.92;

impl Turtle {
    fn new(seed: u32) -> Self {
        Self {
            look: Vec2::ZERO,
            reach: 0.0,
            lids: [1.0; 2],
            tilt: 0.0,
            haste: 1.0,
            walk: None,
            steps: None,
            mouth: Transform::IDENTITY,
            now: ([0.0, 0.0, 0.0, 1.0, 1.0, 0.0], [0.0; 6]),
            blink: Blink { next: 2.0, at: 9.0, long: 0.2 },
            breath: 0.0,
            dice: Dice::new(seed),
        }
    }

    /// Go there (in the frame he stands in) and face that way, in so many steps. Turning on
    /// the spot is walking too.
    pub fn walk(&mut self, from: &Transform, to: Vec3, face: f32, steps: u32) {
        let yaw = from.rotation.to_euler(EulerRot::YXZ).0;
        let turn = (face - yaw + PI).rem_euclid(2.0 * PI) - PI;
        self.walk = Some(Walk { from: (from.translation, yaw), to: (to, yaw + turn), steps: steps.max(2), at: 0.0 });
    }
    pub fn walking(&self) -> bool {
        self.walk.is_some()
    }

    /// The way a cat does it, to somebody it has decided about.
    pub fn slow_blink(&mut self) {
        self.blink = Blink { next: self.dice.range(4.0, 8.0), at: 0.0, long: 1.3 };
    }
}

impl Walk {
    /// Where he is, `c` steps along.
    fn pose(&self, c: f32) -> (Vec3, f32) {
        let t = c / (self.steps - 1) as f32;
        (self.from.0.lerp(self.to.0, t), self.from.1 + (self.to.1 - self.from.1) * t)
    }
    /// The first step and the last are half as long, so that he starts and ends standing square.
    fn body(&self) -> f32 {
        let (n, i, f) = (self.steps as f32, self.at.floor(), self.at.fract());
        let after = |k: f32| if k <= 0.0 { 0.0 } else if k >= n { n - 1.0 } else { k - 0.5 };
        let q = ((f - 0.12) / 0.74).clamp(0.0, 1.0);
        let q = q * q * (3.0 - 2.0 * q);
        after(i) + (after(i + 1.0) - after(i)) * q
    }
    /// Where along the way one of a pair of feet is, and how high.
    fn foot(&self, pair: u32) -> (f32, f32) {
        let (last, i) = ((self.steps - 1) as f32, self.at.floor());
        if i as u32 % 2 == pair {
            let q = (self.at.fract() / 0.60).clamp(0.0, 1.0);
            let lift = (q * PI).sin();
            let q = q * q * (3.0 - 2.0 * q);
            let from = if i < 2.0 { 0.0 } else { (i - 1.0).min(last) };
            (from + ((i + 1.0).min(last) - from) * q, lift)
        } else {
            (i.min(last), 0.0)
        }
    }
    /// Where he is, where his feet are under him, and what the rest of him makes of it.
    fn gait(&self) -> (Transform, Feet, Gait) {
        let (at, yaw) = self.pose(self.body());
        let root = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw));
        let back = root.rotation.inverse();
        let feet = std::array::from_fn(|i| {
            // front left goes with hind right
            let (c, lift) = self.foot(if i == 0 || i == 3 { 0 } else { 1 });
            let (p, a) = self.pose(c);
            (back * (p + Quat::from_rotation_y(a) * stood(i) - at), lift)
        });
        let f = self.at.fract();
        let side = if self.at as u32 % 2 == 0 { 1.0 } else { -1.0 };
        // (the head goes first, and waits for the rest of him)
        let gait = Gait { roll: 0.050 * side * (f * PI).sin(), sway: -0.016 * side * (f * PI).sin(), out: 0.42 * (f * PI * 2.0).sin(), nod: -0.05 * (f * PI * 2.0).sin() };
        (root, feet, gait)
    }
}

/// Where each of his feet is, and how high off the ground (0 to 1).
type Feet = [(Vec3, f32); 4];

/// Where a foot is when he is standing about.
fn stood(i: usize) -> Vec3 {
    body::HIPS[i] * Vec3::new(1.13, 0.0, 1.0) + Vec3::Z * if i < 2 { 0.03 } else { -0.02 }
}

#[derive(Clone, Copy, Default)]
struct Gait {
    roll: f32,
    nod: f32,
    out: f32,
    sway: f32,
}

/// Every part of him, in place. (The lids are said in the head's frame: it carries them.)
struct Figure {
    shell: Transform,
    neck: Transform,
    head: Transform,
    legs: [Transform; 4],
    lids: [Transform; 2],
}

/// `now`: look left, look up, how far out his neck is, his left lid, his right, the tilt of
/// his head. `shut`: how far into a blink.
fn figure(feet: &Feet, g: Gait, now: [f32; 6], breath: f32, shut: f32) -> Figure {
    let [yaw, pitch, reach, left, right, tilt] = now;
    let body = Transform::from_xyz(g.sway, -0.006 + 0.004 * breath, 0.0).with_rotation(Quat::from_euler(EulerRot::YXZ, g.roll * 0.5, 0.0, g.roll));
    let turn = |k: f32| Quat::from_euler(EulerRot::YXZ, yaw * k, -(pitch + g.nod + 0.012 * breath) * k, tilt * k);
    let collar = body.transform_point(body::COLLAR);
    let nape = collar + turn(0.52) * (body::NAPE - body::COLLAR) * (1.0 + 0.42 * (reach + g.out * 0.5)).max(0.35);
    let neck = nape - collar;
    let lid = |side: f32, open: f32| {
        let l = open * (1.0 - shut);
        let l = (if l < 1.0 { -52.0 + 74.0 * l } else { 22.0 + 50.0 * (l - 1.0) }).to_radians();
        // lower at the outside: the other way up he would be angry, and he is not
        Transform::from_translation(body::eye(side)).with_rotation(body::eye_turn(side) * Quat::from_rotation_z(-0.34 * side) * Quat::from_rotation_x(-l))
    };
    Figure {
        shell: body.with_scale(Vec3::new(1.0, 1.0 + 0.007 * breath, 1.0)),
        neck: Transform::from_translation(collar).with_rotation(Quat::from_rotation_arc(Vec3::Z, neck.normalize_or(Vec3::Z))).with_scale(Vec3::new(1.0, 1.0, neck.length())),
        head: Transform::from_translation(nape).with_rotation(turn(1.0)),
        legs: std::array::from_fn(|i| {
            let hip = body.transform_point(body::HIPS[i]);
            let d = feet[i].0 + Vec3::Y * 0.085 * feet[i].1 - hip;
            Transform::from_translation(hip).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Y, d.normalize_or(Vec3::NEG_Y))).with_scale(Vec3::new(1.0, d.length() / body::HIPS[i].y, 1.0))
        }),
        lids: [lid(1.0, left), lid(-1.0, right)],
    }
}

// (where there is nothing to draw him with yet: `ui/dark.rs`)

/// How far a step of an endless walk takes him, in his own units.
const PACE: f32 = 0.36;

/// Out of the middle of it: the first step of a walk and the last are not like the others.
fn midway(steps: f32) -> Walk {
    Walk { from: (Vec3::ZERO, 0.0), to: (Vec3::Z * PACE * 8.0, 0.0), steps: 9, at: 2.0 + steps.rem_euclid(2.0) }
}

/// How far he has come after so many steps.
pub fn gone(steps: f32) -> f32 {
    PACE * (2.0 * (steps / 2.0).floor() + midway(steps).body() - 1.5)
}

/// Him, so many steps along: what he is made of and where it is (in his own frame, nose along
/// +Z; the ground goes by underneath), and whether it is a light. Every second step is the same
/// again.
pub fn stride(steps: f32) -> Vec<(MeshData, Transform, bool)> {
    let (_, feet, gait) = midway(steps).gait();
    // (his head a little to his right, where whoever is looking at him is)
    let f = figure(&feet, gait, [-0.46, 0.13, 0.35, 1.2, 1.2, 0.0], (steps * PI).sin(), 0.0);
    let mut all = vec![(body::shell(), f.shell, false), (body::neck(), f.neck, false), (body::head(), f.head, false), (body::eyes(), f.head, true)];
    all.extend(f.lids.map(|l| (body::lid(), f.head * l, false)));
    all.extend(LEGS.into_iter().zip(f.legs).map(|((side, hind), at)| (body::leg(side, hind), at, false)));
    all
}

#[derive(Component, Clone, Copy)]
enum Part {
    Shell,
    Neck,
    Head,
    Lid(f32),
    Leg(usize),
}

impl Art {
    /// Him, standing in `at`'s frame with his feet on its ground.
    pub fn turtle(&self, commands: &mut Commands, at: Transform, seed: u32) -> Entity {
        let paint = || MeshMaterial3d(self.paint.clone());
        commands
            .spawn((Turtle::new(seed), at, Visibility::default()))
            .with_children(|p| {
                p.spawn((Part::Shell, Mesh3d(self.shell.clone()), paint(), Transform::default()));
                p.spawn((Part::Neck, Mesh3d(self.neck.clone()), paint(), Transform::default()));
                for (i, leg) in self.legs.iter().enumerate() {
                    p.spawn((Part::Leg(i), Mesh3d(leg.clone()), paint(), Transform::from_translation(body::HIPS[i])));
                }
                p.spawn((Part::Head, Mesh3d(self.head.clone()), paint(), Transform::from_translation(body::NAPE))).with_children(|p| {
                    p.spawn((Mesh3d(self.eyes.clone()), MeshMaterial3d(self.glow.clone())));
                    for side in [1.0f32, -1.0] {
                        p.spawn((Part::Lid(side), Mesh3d(self.lid.clone()), paint(), Transform::from_translation(body::eye(side))));
                    }
                });
            })
            .id()
    }
}

/// Critically damped, so that it leaves slowly and arrives slowly, like everything he does.
fn drift(x: &mut f32, v: &mut f32, to: f32, quick: f32, dt: f32) {
    let a = quick * quick * (to - *x) - 2.0 * quick * *v;
    *v += a * dt;
    *x += *v * dt;
}

fn animate(time: Res<Time<Real>>, cam: Res<TankCam>, mut turtles: Query<(&mut Turtle, &mut Transform, &Children), Without<Part>>, mut parts: Query<(&Part, &mut Transform, Option<&Children>)>) {
    let dt = cam.dt(&time);
    for (mut t, mut root, kids) in &mut turtles {
        let t = &mut *t;
        t.breath += dt;
        // ---- his feet, wherever they are standing
        let (mut feet, mut gait): (Feet, _) = (std::array::from_fn(|i| (stood(i), 0.0)), Gait::default());
        if let Some(s) = t.steps {
            (_, feet, gait) = midway(s).gait();
        } else if let Some(w) = &mut t.walk {
            w.at += dt / STEP;
            if w.at >= w.steps as f32 {
                let to = w.to;
                *root = Transform::from_translation(to.0).with_rotation(Quat::from_rotation_y(to.1));
                t.walk = None;
            } else {
                (*root, feet, gait) = w.gait();
            }
        }
        // ---- his head, which takes its time
        let want = [t.look.x, t.look.y, t.reach, t.lids[0], t.lids[1], t.tilt];
        let h = t.haste;
        for (i, k) in [2.6, 2.6, 3.0, 9.0, 9.0, 2.2].into_iter().enumerate() {
            let k = if i < 3 { k * h } else { k };
            for _ in 0..2 {
                drift(&mut t.now.0[i], &mut t.now.1[i], want[i], k, dt * 0.5);
            }
        }
        // ---- a blink, now and then
        t.blink.at += dt;
        t.blink.next -= dt;
        if t.blink.next <= 0.0 {
            let slow = t.dice.unit() < 0.22;
            t.blink = Blink { next: t.dice.range(2.8, 6.5), at: 0.0, long: if slow { 0.95 } else { 0.24 } };
        }
        let b = (t.blink.at / t.blink.long).clamp(0.0, 1.0);
        let shut = if b < 1.0 { (b * PI).sin().powf(0.6).min(1.0) } else { 0.0 };

        let f = figure(&feet, gait, t.now.0, (t.breath * 1.25).sin(), shut);
        t.mouth = f.head;
        let mut head = None;
        for e in kids.iter() {
            let Ok((part, mut now, _)) = parts.get_mut(e) else { continue };
            *now = match *part {
                Part::Shell => f.shell,
                Part::Neck => f.neck,
                Part::Head => {
                    head = Some(e);
                    f.head
                }
                Part::Leg(i) => f.legs[i],
                Part::Lid(_) => continue,
            };
        }
        // (the lids are the head's)
        let Some(kids) = head.and_then(|h| parts.get(h).ok()).and_then(|(_, _, k)| k.map(|k| k.iter().collect::<Vec<_>>())) else { continue };
        for e in kids {
            if let Ok((Part::Lid(side), mut now, _)) = parts.get_mut(e) {
                *now = f.lids[usize::from(*side < 0.0)];
            }
        }
    }
}

// ------------------------------------------------------------------ the kitchen

/// The tank and all that is round it.
#[derive(Component)]
struct Tank {
    him: Entity,
    /// What he will do next, and what he is doing.
    plan: VecDeque<Beat>,
    beat: Beat,
    at: f32,
    rounds: u32,
    dice: Dice,
    /// How much of the tapping he has had, in taps. It wears off.
    fuss: f32,
    /// Nobody has been looking for this long.
    alone: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Beat {
    /// Look there (his left, up), for so many seconds.
    Look(f32, f32, f32),
    /// You.
    You(f32),
    /// Over to the glass.
    Come,
    /// Turn to face this way, in so many steps.
    Turn(f32, u32),
    Bump,
    /// One eye open.
    Doze(f32),
    /// Not in.
    In(f32),
    /// The signal goes, and when it comes back he is somewhere else.
    Cut,
}

/// Where he starts from, and where his nose is on the glass.
const FAR: Vec3 = Vec3::new(0.10, 0.0, -1.50);
const NEAR: Vec3 = Vec3::new(0.0, 0.0, tank::GLASS - body::NAPE.z - body::BEAK + 0.06);
/// Which way the window is, from the far end.
const WINDOW: f32 = PI + 0.56;

/// One time round. The first is short: whoever has just started the game should see him come to
/// the glass before they have found the button.
fn round_of(n: u32, dice: &mut Dice) -> VecDeque<Beat> {
    let mut v = VecDeque::new();
    if n == 0 {
        v.extend([Beat::You(0.9), Beat::Come, Beat::You(2.2), Beat::Bump, Beat::You(3.0), Beat::Look(0.62, -0.16, 2.6), Beat::You(3.4)]);
    } else {
        // he has been looking at the moon. He looks at it a good deal lately.
        v.extend([Beat::Look(0.0, 0.42, dice.range(4.5, 7.0)), Beat::Look(-0.85, 0.05, 1.8), Beat::Turn(0.0, 7), Beat::You(1.2), Beat::Come, Beat::You(2.4), Beat::Bump]);
        if dice.unit() < 0.5 {
            v.push_back(Beat::Bump);
        }
        v.push_back(Beat::You(dice.range(2.5, 4.5)));
    }
    for _ in 0..2 {
        match (dice.unit() * 4.0) as u32 {
            // the strawberry, the way out, the lamp
            0 => v.push_back(Beat::Look(-0.70, -0.24, 2.8)),
            1 => v.push_back(Beat::Look(0.95, 0.10, 3.2)),
            2 => v.push_back(Beat::Look(0.40, 0.50, 2.4)),
            _ => v.push_back(Beat::Look(-0.95, 0.12, 2.6)),
        }
        v.push_back(Beat::You(dice.range(2.0, 4.0)));
    }
    if dice.unit() < 0.7 {
        v.extend([Beat::Doze(dice.range(6.0, 10.0)), Beat::You(2.0)]);
    }
    v.extend([Beat::Bump, Beat::You(2.6), Beat::Cut]);
    v
}

fn keep_house(mut commands: Commands, time: Res<Time<Real>>, art: Res<Art>, mut cam: ResMut<TankCam>, watched: Query<(), With<tube::Tube>>, mut tank: Query<(Entity, &mut Tank)>) {
    let on = !watched.is_empty();
    if let Ok((e, mut t)) = tank.single_mut() {
        // (long enough for a screen to be put up in place of another)
        t.alone = if on { 0.0 } else { t.alone + time.delta_secs() };
        if t.alone > 1.5 {
            commands.entity(e).despawn();
        }
        return;
    }
    if !on {
        return;
    }
    (cam.lost, cam.jolt) = (1.0, 0.0);
    let on_set = RenderLayers::layer(TANK);
    let him = art.turtle(&mut commands, Transform::from_translation(FAR), 3);
    let mut dice = Dice::new(rand::random::<u32>() | 1);
    let mut plan = round_of(0, &mut dice);
    let beat = plan.pop_front().unwrap_or(Beat::You(1.0));
    commands
        .spawn((Tank { him, plan, beat, at: 0.0, rounds: 1, dice, fuss: 0.0, alone: 0.0 }, OnSet(TANK), Transform::from_translation(STAGE), Visibility::default()))
        .with_children(|p| {
            p.spawn((Mesh3d(art.kitchen.0.clone()), MeshMaterial3d(art.paint.clone())));
            p.spawn((Mesh3d(art.kitchen.1.clone()), MeshMaterial3d(art.glow.clone()), bevy::light::NotShadowCaster));
            let (eye, aim) = (Vec3::new(0.12, 1.22, 4.25), Vec3::new(0.0, 0.70, 0.0));
            p.spawn((
                Camera3d::default(),
                Camera { order: -3, clear_color: ClearColorConfig::Custom(Color::srgb(0.03, 0.04, 0.09)), ..default() },
                RenderTarget::Image(cam.picture.clone().into()),
                Hdr,
                bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted,
                Projection::from(PerspectiveProjection { fov: 34f32.to_radians(), near: 0.1, far: 40.0, ..default() }),
                crate::toon::camera_bundle(),
                on_set.clone(),
                AmbientLight { color: Color::srgb(0.52, 0.66, 1.0), brightness: 950.0, ..default() },
                OwnLook { saturation: 1.12, exposure: 0.0, ink: Color::srgb(0.045, 0.05, 0.14), px: 1.0, fade: (60.0, 90.0), rim: Some((Vec3::new(-0.6, 0.6, -0.5), 0.35, Color::srgb(0.55, 0.75, 1.0))) },
                Transform::from_translation(eye).looking_at(aim, Vec3::Y),
            ));
            // the lamp: over his left shoulder and a little our side of him, so that it is on
            // his face
            let (bulb, on) = (Vec3::new(1.75, 3.5, 2.5), Vec3::new(-0.1, 0.1, -0.6));
            p.spawn((
                SpotLight { color: Color::srgb(1.0, 0.83, 0.58), intensity: lumens(8200.0, bulb.distance(on)), range: 24.0, radius: 0.0, inner_angle: 0.42, outer_angle: 0.62, shadows_enabled: true, ..default() },
                on_set.clone(),
                Transform::from_translation(bulb).looking_at(on, Vec3::Y),
            ));
            // the glow of it on the wall behind
            p.spawn((PointLight { color: Color::srgb(1.0, 0.70, 0.36), intensity: lumens(3000.0, 1.3), range: 5.0, ..default() }, on_set.clone(), Transform::from_translation(tank::LAMP + Vec3::new(-0.35, -0.35, 0.45))));
            // and the night, through the window
            p.spawn((PointLight { color: Color::srgb(0.45, 0.68, 1.0), intensity: lumens(1500.0, 3.0), range: 14.0, ..default() }, on_set, Transform::from_xyz(-2.6, 2.6, -1.9)));
        })
        .add_child(him);
}

/// What he does all night.
fn live(time: Res<Time<Real>>, mut cam: ResMut<TankCam>, mut tanks: Query<&mut Tank>, mut turtles: Query<(&mut Turtle, &mut Transform)>, mut knock: MessageWriter<Knock>) {
    let dt = cam.dt(&time);
    // (the picture settles by itself)
    if cam.jolt > 0.0 {
        cam.jolt = (cam.jolt - dt * 2.6).max(0.0);
    }
    for mut tank in &mut tanks {
        let tank = &mut *tank;
        let Ok((mut him, mut tf)) = turtles.get_mut(tank.him) else { continue };
        tank.fuss = (tank.fuss - dt * 0.35).max(0.0);
        if std::mem::take(&mut cam.tapped) {
            tank.fuss += 1.0;
            // (he finishes what he is doing with his feet, and with his head)
            if !him.walking() && !matches!(tank.beat, Beat::Cut | Beat::Bump) {
                (tank.beat, tank.at) = (if tank.fuss > 3.0 { Beat::In(4.2) } else { Beat::You(2.6) }, 0.0);
            }
        }
        let (was, at) = (tank.at, tank.at + dt);
        tank.at = at;
        let past = |t: f32| was < t && at >= t;
        (him.reach, him.haste) = (0.0, 1.0);
        him.tilt = 0.0;
        him.lids = [1.0; 2];
        // looking into the camera, which is up on something
        let you = Vec2::new(0.02, if tf.translation.z > -0.8 { 0.20 } else { 0.10 });
        let mut lost: f32 = 0.0;
        let done = match tank.beat {
            Beat::Look(yaw, up, long) => {
                him.look = Vec2::new(yaw, up);
                him.lids = [1.12; 2];
                at > long
            }
            Beat::You(long) => {
                him.look = you;
                him.lids = [1.18; 2];
                if long > 2.3 {
                    // he has all night
                    him.tilt = 0.10 * (tank.rounds as f32 * 2.4).sin();
                    if past(1.1) {
                        him.slow_blink();
                    }
                }
                at > long
            }
            Beat::Come => {
                if was == 0.0 {
                    him.walk(&tf, NEAR, 0.0, 6);
                }
                him.look = you;
                at > 0.2 && !him.walking()
            }
            Beat::Turn(face, steps) => {
                if was == 0.0 {
                    let here = tf.translation;
                    him.walk(&tf, here, face, steps);
                }
                // the head gets there first
                him.look = Vec2::new(if him.walking() { -0.45 } else { 0.0 }, 0.08);
                at > 0.2 && !him.walking()
            }
            Beat::Bump => {
                // back a little; think about it; there
                const HIT: f32 = 1.02;
                him.look = you * Vec2::new(1.0, if at > 0.5 { 0.35 } else { 0.8 });
                (him.reach, him.haste) = match at {
                    t if t < 0.86 => (-0.42, 1.0),
                    t if t < HIT + 0.05 => (0.95, 7.0),
                    _ => (-0.10, 2.2),
                };
                him.lids = if (HIT - 0.06..HIT + 0.42).contains(&at) { [0.0; 2] } else { [1.12; 2] };
                if past(HIT) {
                    cam.jolt = 1.0;
                    knock.write(Knock { again: tank.plan.front() == Some(&Beat::Bump) });
                }
                at > 1.9
            }
            Beat::Doze(long) => {
                him.look = Vec2::new(-0.16, -0.34);
                him.reach = -0.55;
                him.haste = 0.6;
                // he does not sleep like someone who trusts the room
                let t = ((at - 1.0) / 1.6).clamp(0.0, 1.0);
                him.lids = [1.0 - t, 1.0 - 0.52 * t];
                at > long
            }
            Beat::In(long) => {
                him.look = Vec2::new(0.0, -0.12);
                // and then one eye, to see whether that is over
                (him.reach, him.haste, him.lids) = match long - at {
                    left if left > 1.6 => (-1.0, 4.0, [0.0; 2]),
                    left if left > 0.6 => (-0.8, 1.2, [0.9, 0.0]),
                    _ => (-0.3, 1.0, [1.0; 2]),
                };
                at > long
            }
            Beat::Cut => {
                lost = 1.0 - ((at - 0.45).abs() - 0.25).clamp(0.0, 0.25) * 4.0;
                if past(0.45) {
                    *tf = Transform::from_translation(FAR).with_rotation(Quat::from_rotation_y(WINDOW));
                    him.now = ([0.0, 0.35, 0.0, 1.0, 1.0, 0.0], [0.0; 6]);
                }
                if at > 0.45 {
                    him.look = Vec2::new(0.0, 0.40);
                }
                at > 1.0
            }
        };
        // the first second or so there is nobody on the line
        cam.lost = if tank.rounds == 1 && cam.lost > 0.0 && tank.beat != Beat::Cut { (cam.lost - dt * 1.4).max(0.0) } else { lost };
        if done {
            if tank.plan.is_empty() {
                tank.plan = round_of(tank.rounds, &mut tank.dice);
                tank.rounds += 1;
            }
            tank.beat = tank.plan.pop_front().unwrap_or(Beat::You(2.0));
            tank.at = 0.0;
        }
    }
}

/// A finger on the glass. It is the wrong glass, but it is as near as anybody gets.
fn tap(desk: Option<Res<crate::audio::Desk>>, mut cam: ResMut<TankCam>, glass: Query<&Interaction, (Changed<Interaction>, With<tube::Glass>)>) {
    use crate::mixer::{Cmd, Cue};
    if glass.iter().any(|i| *i == Interaction::Pressed) {
        (cam.tapped, cam.jolt) = (true, cam.jolt.max(0.5));
        if let Some(desk) = &desk {
            desk.say(Cmd::Play(Cue { db: -9.0, pitch: 6.0, pan: 0.34, ..Cue::new(crate::messages::Sfx::Tank) }));
        }
    }
}

/// Heard through the glass, a very long way off.
fn knocks(mut knock: MessageReader<Knock>, desk: Option<Res<crate::audio::Desk>>) {
    use crate::mixer::{Cmd, Cue};
    for k in knock.read() {
        if let Some(desk) = &desk {
            desk.say(Cmd::Play(Cue { db: if k.again { -5.0 } else { -7.0 }, pan: 0.34, ..Cue::new(crate::messages::Sfx::Tank) }));
        }
    }
}
