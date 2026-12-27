//! Everything you bonk leaves.
//!
//! The planets are tiny, so a hard enough hit sends a body off the edge of the world. It holds
//! for a heartbeat, flattened by the blow (the BODY stops, so the game never has to), then goes:
//! low and fast over the horizon, dragging a streak of the weapon's own light, until it is a
//! twinkle. And then it comes round again, because there is nowhere for it to go. It joins the
//! ring.
//!
//! The ring is the score. Every body in it is one you put there, laid down from the inside out
//! in the order you did it, and the dust between them is stained by the weapons you did it with,
//! so no two runs leave the same ring. A boss flies outside it, as a moon.
//!
//! Presentation only, on every machine: the host and a solo game announce their dead from
//! `combat::apply_hits`, a joiner from the wire (`netenemy`), and nothing here is ever read by
//! the simulation.

use crate::bits::{self, Bits, Blow};
use crate::config::*;
use crate::planet::{CurrentPlanet, Keepsake, StageScoped};
use crate::horde::HordeMat;
use crate::player::PlayerRig;
use crate::sphere;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshTag, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use rand::Rng;
use std::collections::{HashMap, VecDeque};

/// How heavy the thing was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heft {
    Crowd,
    /// An elite of the horde or a miniboss.
    Elite,
    /// The stage boss.
    Boss,
}

impl Heft {
    fn weight(self) -> f32 {
        [1.0, 2.2, 6.0][self as usize]
    }
}

/// Something was hit hard enough to leave the planet.
#[derive(Message, Clone)]
pub struct Gone {
    /// What it looked like, and which one it was (`horde::killed` keeps the individual).
    pub mesh: Handle<Mesh>,
    pub mat: Handle<HordeMat>,
    pub tag: MeshTag,
    pub pos: Vec3,
    pub scale: f32,
    /// The way the blow pushed it. Zero = nobody can say: away from the nearest astronaut.
    pub way: Vec3,
    pub heft: Heft,
    pub crit: bool,
    /// The colour of what hit it (zero = whatever the nearest astronaut is holding), and of the
    /// body itself.
    pub tint: Vec3,
    pub body: Vec3,
    /// Seconds before it goes (the beads of a worm leave one after another).
    pub wait: f32,
    /// Its name on the wire, so a host can tell its joiners it was killed (`netenemy`).
    pub net: Option<u16>,
}

/// A place in the ring: an angle round it, how far out (in planet radii), how far off its plane.
#[derive(Clone, Copy, Debug)]
struct Slot {
    angle: f32,
    far: f32,
    lift: f32,
}

/// A body on its way up.
#[derive(Component)]
pub struct Flier {
    wait: f32,
    /// Hit-lag left, out of how much.
    hold: f32,
    held: f32,
    age: f32,
    from: Vec3,
    up: Vec3,
    /// Which way it leaves (unit), and how fast.
    way: Vec3,
    speed: f32,
    /// The pose it is struck in: its back to where it is going.
    pose: Quat,
    scale: f32,
    heft: Heft,
    tint: Vec3,
    body: Vec3,
    crit: bool,
    slot: Slot,
    puffed: f32,
    twinkled: bool,
}

/// A body that has arrived.
#[derive(Component)]
pub struct Rider {
    slot: Slot,
    axis: Vec3,
    rate: f32,
    turn: f32,
    scale: f32,
}

/// Somebody nobody hit: he has gone up there by himself, and keeps the place he came to. (The
/// ring takes a minute to bring him into line.)
#[derive(Component)]
pub struct Guest {
    slot: Slot,
    /// A light he carries: where on him.
    pub lamp: Vec3,
}

/// The sheet of dust between the bodies.
#[derive(Component)]
pub struct RingDust;

#[derive(Default, Clone, Copy)]
struct Band {
    tint: Vec3,
    n: u32,
}

#[derive(Resource)]
pub struct Orbit {
    /// The ring's own north, and its zero.
    axis: Vec3,
    zero: Vec3,
    turned: f32,
    /// How many have gone up from this world.
    pub count: u32,
    pub moons: u32,
    bands: [Band; ORBIT_BANDS],
    stained: bool,
    riders: VecDeque<Entity>,
    /// Bodies as they look from far away, by the mesh they were made from.
    far: HashMap<AssetId<Mesh>, Handle<Mesh>>,
    paint: Handle<StandardMaterial>,
    sheet: Handle<Mesh>,
    dust: Handle<StandardMaterial>,
}

impl Default for Orbit {
    fn default() -> Self {
        Self::about(Vec3::Y)
    }
}

impl Orbit {
    /// A new world's sky. The ring sits on it like a collar: look the world in the face (every
    /// one of them has one, `relief`) and its near side passes under the chin.
    pub fn round(planet: &CurrentPlanet) -> Self {
        let (face, brow) = planet.terrain.relief.face;
        Self::about((brow * ORBIT_COLLAR.cos() + face * ORBIT_COLLAR.sin()).normalize_or(Vec3::Y))
    }

    fn about(axis: Vec3) -> Self {
        Self {
            axis,
            zero: axis.any_orthonormal_vector(),
            turned: 0.0,
            count: 0,
            moons: 0,
            bands: [Band::default(); ORBIT_BANDS],
            stained: true,
            riders: VecDeque::new(),
            far: HashMap::new(),
            paint: Handle::default(),
            sheet: Handle::default(),
            dust: Handle::default(),
        }
    }

    /// The ring's zero and its quarter turn, as they stand now.
    fn hands(&self) -> (Vec3, Vec3) {
        let u = Quat::from_axis_angle(self.axis, self.turned) * self.zero;
        (u, self.axis.cross(u))
    }

    fn at(&self, s: Slot, radius: f32) -> Vec3 {
        let (u, v) = self.hands();
        ((u * s.angle.cos() + v * s.angle.sin()) * s.far + self.axis * s.lift) * radius
    }

    /// The angle on the ring nearest to a direction, in the ring's own turning frame.
    fn angle_of(&self, d: Vec3) -> f32 {
        let (u, v) = self.hands();
        d.dot(v).atan2(d.dot(u))
    }

    /// Lay the next body down: its band, its stain, its slot.
    fn book(&mut self, leaves: Vec3, heft: Heft, tint: Vec3, rng: &mut impl Rng) -> Slot {
        let angle = self.angle_of(leaves) + rng.gen_range(-0.55..0.55);
        if heft == Heft::Boss {
            self.moons += 1;
            return Slot { angle, far: ORBIT_FAR + 0.12 + 0.10 * self.moons as f32, lift: rng.gen_range(-0.05..0.05) };
        }
        let b = (self.count / ORBIT_PER_BAND) as usize % ORBIT_BANDS;
        self.count += 1;
        self.stained = true;
        let band = &mut self.bands[b];
        band.tint = (band.tint * band.n as f32 + tint) / (band.n + 1) as f32;
        band.n += 1;
        let k = (b as f32 + rng.gen_range(0.0..1.0)) / ORBIT_BANDS as f32;
        Slot { angle, far: ORBIT_NEAR + (ORBIT_FAR - ORBIT_NEAR) * k, lift: rng.gen_range(-1.0..1.0f32).powi(3) * 0.035 }
    }

    /// A place for whoever has come up here by himself, right where he is.
    pub fn receive(&self, pos: Vec3, lamp: Vec3, radius: f32) -> Guest {
        let p = pos / radius;
        let lift = p.dot(self.axis);
        Guest { slot: Slot { angle: self.angle_of(p), far: (p - self.axis * lift).length(), lift }, lamp }
    }

    /// The ring's own north (the last picture is framed by it).
    pub fn axis(&self) -> Vec3 {
        self.axis
    }
}

pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut orbit = Orbit::default();
    orbit.paint = materials.add(StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
    orbit.dust = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    orbit.sheet = meshes.add(dust_mesh());
    commands.insert_resource(orbit);
}

/// A new world has no ring yet.
pub fn fresh_sky(mut commands: Commands, planet: Option<Res<CurrentPlanet>>, mut orbit: ResMut<Orbit>, sheets: Query<(), With<RingDust>>) {
    let Some(planet) = planet else { return };
    if !planet.is_changed() && !sheets.is_empty() {
        return;
    }
    let old = std::mem::replace(&mut *orbit, Orbit::round(&planet));
    orbit.far = old.far;
    orbit.paint = old.paint;
    orbit.sheet = old.sheet;
    orbit.dust = old.dust;
    if sheets.is_empty() {
        commands.spawn((
            RingDust,
            Mesh3d(orbit.sheet.clone()),
            MeshMaterial3d(orbit.dust.clone()),
            Transform::from_scale(Vec3::splat(planet.radius)),
            Visibility::Hidden,
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
            StageScoped,
            Keepsake,
        ));
    }
}

/// Which way a body leaves, for the best view of it: the way it was knocked, swung round toward
/// where the camera is looking, and lifted the more it had to be. A hit from behind Milo goes
/// past his shoulder and over the horizon in front, never out through the lens.
fn show(way: Vec3, up: Vec3, look: Option<Vec3>, rng: &mut impl Rng) -> Vec3 {
    let flat = |v: Vec3| (v - up * v.dot(up)).try_normalize();
    let look = look.and_then(flat);
    let knock = flat(way).or(look).unwrap_or(sphere::tangent_frame(up).0);
    let look = look.unwrap_or(knock);
    let off = look.cross(knock).dot(up).atan2(look.dot(knock));
    let swung = Quat::from_axis_angle(up, off * 0.46 + rng.gen_range(-0.07..0.07)) * look;
    // Nearly level: the top of the picture is only four degrees over the horizontal, and on a
    // world this small the ground falls away under anything that goes straight.
    let lift = (0.02 + 0.22 * (off.abs() / std::f32::consts::PI) + rng.gen_range(-0.01..0.04)).max(0.012);
    (swung * lift.cos() + up * lift.sin()).normalize()
}

/// Up, all of them, and a little apart: what comes out of the ice is a fountain.
fn fountain(up: Vec3, rng: &mut impl Rng) -> Vec3 {
    let (t, b) = sphere::tangent_frame(up);
    (up + t * rng.gen_range(-0.30..0.30) + b * rng.gen_range(-0.30..0.30)).normalize()
}

/// The dead, turned into fliers.
#[allow(clippy::too_many_arguments)]
pub fn launch(
    mut commands: Commands,
    mut gone: MessageReader<Gone>,
    planet: Option<Res<CurrentPlanet>>,
    mut orbit: ResMut<Orbit>,
    mut bits: Option<ResMut<Bits>>,
    (save, mut gate, time, assets): (Res<crate::save::MetaSave>, ResMut<crate::fx::FlashGate>, Res<Time>, Option<Res<crate::enemies::EnemyAssets>>),
    cam: Query<&Transform, With<PlayerRig>>,
    fliers: Query<(), With<Flier>>,
    astronauts: Query<(&Transform, Option<&crate::milo::Milo>), Or<(With<crate::player::Player>, With<crate::remote::RemoteAstronaut>)>>,
    rink: Res<crate::worlds::brrrr9::cut::Rink>,
) {
    if planet.is_none() {
        gone.clear();
        return;
    }
    let mut rng = rand::thread_rng();
    let look = cam.single().ok().map(|c| Vec3::from(c.forward()));
    // (a film sends up in three seconds, all over the world, what a run sends up in ten minutes:
    // no limit for its extras, who are hit from nowhere, and each to the ring over his own head)
    let film = crate::dev_flag("--film");
    let most = if film { 4 * ORBIT_RIDERS } else { ORBIT_FLIERS };
    let mut room = most.saturating_sub(fliers.iter().len());
    for g in gone.read() {
        // (whoever went through the ice comes up over the horizon, straight up, and big enough to be made out)
        let through = rink.way_out(g.pos);
        let geyser = through.map(|(at, wait)| Gone { pos: at * (g.pos.length() - 0.8), way: at * 9.0, wait, scale: g.scale * 1.5, ..g.clone() });
        let g = geyser.as_ref().unwrap_or(g);
        let up = g.pos.normalize_or(Vec3::Y);
        let near = astronauts.iter().min_by(|a, b| a.0.translation.distance_squared(g.pos).total_cmp(&b.0.translation.distance_squared(g.pos)));
        let knock = if g.way.length_squared() > 1e-4 { g.way } else { near.map_or(Vec3::ZERO, |(t, _)| g.pos - t.translation) };
        let tint = if g.tint.length_squared() > 1e-4 {
            g.tint
        } else {
            near.and_then(|(_, m)| m?.holding()).map_or(bits::GOLD, |w| bits::lin(w.def().color))
        };
        let way = if through.is_some() { fountain(up, &mut rng) } else { show(knock, up, look, &mut rng) };
        let extra = film && g.way == Vec3::ZERO;
        let slot = orbit.book(if extra { up } else { way + up * 0.6 }, g.heft, tint, &mut rng);
        if let Some(bits) = bits.as_deref_mut() {
            // Photosensitivity: the white star is a flash, and flashes draw on the screen's one
            // under-3/s budget. A boss always gets its star (one a stage) and spends it too.
            let now = time.elapsed_secs();
            let star = !save.accessibility.photosensitive
                || if g.heft == Heft::Boss {
                    gate.mark(now);
                    true
                } else {
                    gate.allow(now)
                };
            if star && g.wait <= 0.0 {
                bits.star(&Blow { pos: g.pos, up, way: knock, tint, body: g.body, weight: g.heft.weight(), force: 1.0, crit: g.crit });
            }
        }
        if room == 0 {
            // the sky is full of them already: this one is only counted (and stains the ring)
            continue;
        }
        room -= 1;
        let i = g.heft as usize;
        let hold = ORBIT_HOLD[i] * if g.crit { 1.5 } else { 1.0 };
        let flat = (way - up * way.dot(up)).normalize_or(sphere::tangent_frame(up).0);
        // (his bones show for the moment it happens, and not for ever after)
        let mat = match &assets {
            Some(a) if g.mat == a.struck_mat => a.horde_mat.clone(),
            _ => g.mat.clone(),
        };
        commands.spawn((
            Flier {
                wait: g.wait,
                hold,
                held: hold,
                age: 0.0,
                from: g.pos,
                up,
                way,
                speed: ORBIT_SPEED[i] * rng.gen_range(0.9..1.12) * if g.crit { 1.12 } else { 1.0 },
                pose: sphere::frame_quat(up, -flat),
                scale: g.scale,
                heft: g.heft,
                tint,
                body: g.body,
                crit: g.crit,
                slot,
                puffed: 0.0,
                twinkled: false,
            },
            Mesh3d(g.mesh.clone()),
            MeshMaterial3d(mat),
            crate::horde::killed(g.tag.clone()),
            Transform::from_translation(g.pos).with_rotation(sphere::frame_quat(up, -flat)).with_scale(Vec3::splat(g.scale)),
            NotShadowCaster,
            StageScoped,
            Keepsake,
        ));
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Where a flier is `age` seconds after it left, before the ring takes it.
pub fn flung(from: Vec3, way: Vec3, speed: f32, age: f32) -> Vec3 {
    from + way * speed / ORBIT_DRAG * (1.0 - (-ORBIT_DRAG * age).exp())
}

/// Where it is with the ring reaching for it at `want`: direction and height each ease over, so
/// the path bends round the world, and it skims a hilltop rather than going through it.
fn path(f: &Flier, age: f32, want: Vec3, planet: &CurrentPlanet) -> Vec3 {
    let free = flung(f.from, f.way, f.speed, age);
    let k = smooth((age - ORBIT_SETTLE_AT) / ORBIT_SETTLE_SECS);
    let (fr, wr) = (free.length(), want.length());
    let (fd, wd) = (free / fr.max(1e-3), want / wr.max(1e-3));
    let d = sphere::step_toward(fd, wd, fd.angle_between(wd) * k);
    let r = fr + (wr - fr) * k;
    // (thirty metres up there are no hills left to miss)
    if r > planet.radius + 30.0 { d * r } else { d * r.max(planet.surface(d) + 0.55 * f.scale.min(2.5)) }
}

/// How much bigger than life it is drawn: far things are cheated large so they still read.
fn cheat(age: f32, heft: Heft) -> f32 {
    1.0 + smooth(age / 1.4) * [1.15, 0.85, 0.35][heft as usize]
}

#[allow(clippy::type_complexity)]
pub fn fly(
    mut commands: Commands,
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    mut orbit: ResMut<Orbit>,
    mut bits: Option<ResMut<Bits>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(Entity, &mut Flier, &mut Transform, &mut Mesh3d)>,
    mut riders: Query<(&mut Rider, &mut Transform), Without<Flier>>,
    mut dust: Query<(&mut Transform, &mut Visibility), (With<RingDust>, Without<Flier>, Without<Rider>)>,
    mut guests: Query<(&mut Guest, &mut Transform), (Without<Flier>, Without<Rider>, Without<RingDust>)>,
) {
    let Some(planet) = planet else { return };
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut rng = rand::thread_rng();
    orbit.turned = (orbit.turned + ORBIT_TURN * dt) % std::f32::consts::TAU;

    for (e, mut f, mut tf, mut mesh) in &mut q {
        if f.wait > 0.0 {
            f.wait -= dt;
            continue;
        }
        if f.hold > 0.0 {
            // struck: flat against the blow, shivering, going nowhere yet
            f.hold -= dt;
            let k = (f.hold / f.held.max(1e-3)).clamp(0.0, 1.0);
            let shiver = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0)) * 0.07 * f.scale;
            tf.translation = f.from + shiver;
            tf.rotation = f.pose;
            tf.scale = Vec3::new(1.22, 1.12, 0.52 + 0.16 * (1.0 - k)) * f.scale;
            if f.hold <= 0.0 {
                if let Some(bits) = bits.as_deref_mut() {
                    let foot = planet.surface_point(f.up);
                    bits.leave(&Blow { pos: f.from, up: f.up, way: f.way, tint: f.tint, body: f.body, weight: f.heft.weight(), force: 1.0, crit: f.crit }, foot);
                }
            }
            continue;
        }
        f.age += dt;
        let a = f.age;
        let pos = path(&f, a, orbit.at(f.slot, planet.radius), &planet);

        // tumbling head over heels, hard at first, and stretched out along the way it goes
        let turn = 1.1 * a + ORBIT_TUMBLE / 1.6 * (1.0 - (-1.6 * (a - 0.05).max(0.0)).exp());
        let right = f.pose * Vec3::X;
        tf.rotation = Quat::from_axis_angle(right, turn) * f.pose;
        let long = 1.0 + 0.9 * (-a / 0.07).exp();
        let s = f.scale * cheat(a, f.heft);
        tf.scale = Vec3::new(s / long.sqrt(), s / long.sqrt(), s * long);
        tf.translation = pos;

        if let Some(bits) = bits.as_deref_mut() {
            // the streak: the weapon's light, thinning out behind it
            let bright = 1.0 - smooth((a - 0.75) / 0.8);
            if bright > 0.0 {
                let tail = flung(f.from, f.way, f.speed, (a - 0.17).max(0.0));
                let w = (0.34 * f.scale).min(1.2) * (0.55 + 0.45 * bright);
                bits.streak(pos, tail, w, f.tint * (0.9 + 1.4 * bright), bright);
            }
            // the big ones drag smoke after them
            let flown = pos.distance(f.from);
            let heavy = f.heft.weight();
            if heavy > 1.5 && flown < 12.0 * heavy.sqrt() && flown - f.puffed > 2.2 * heavy.sqrt() {
                f.puffed = flown;
                let fade = 1.0 - flown / (14.0 * heavy.sqrt());
                bits.smoke(pos, f.up, f.way * 6.0, 0.34 * f.scale.min(3.0) * fade, rng.gen_range(0.4..0.7), bits::SMOKE, bits::SMOKE * 0.75);
            }
        }
        if !f.twinkled && a > ORBIT_TWINKLE_AT + 0.12 * f.slot.angle.sin() {
            f.twinkled = true;
            if let Some(bits) = bits.as_deref_mut() {
                let size = [2.6, 5.0, 11.0][f.heft as usize];
                bits.glint(pos, size, [0.34, 0.5, 0.9][f.heft as usize], bits::WHITE_HOT.lerp(f.tint * 3.0, 0.35));
            }
            // from here on it is a few pixels tall, and there may be hundreds of them
            if f.heft != Heft::Boss {
                let id = mesh.0.id();
                let far = match orbit.far.get(&id) {
                    Some(h) => Some(h.clone()),
                    None => {
                        let made = meshes.get(id).and_then(|m| far_mesh(m, 9.0)).map(|m| meshes.add(m));
                        if let Some(h) = &made {
                            orbit.far.insert(id, h.clone());
                        }
                        made
                    }
                };
                if let Some(h) = far {
                    mesh.0 = h;
                    commands.entity(e).try_remove::<(MeshMaterial3d<HordeMat>, MeshTag)>().try_insert(MeshMaterial3d(orbit.paint.clone()));
                }
            }
        }
        if a >= ORBIT_SETTLE_AT + ORBIT_SETTLE_SECS {
            commands.entity(e).try_remove::<Flier>().try_insert(Rider {
                slot: f.slot,
                axis: right,
                rate: rng.gen_range(0.25..1.1) * if rng.gen_bool(0.5) { 1.0 } else { -1.0 },
                turn: 0.0,
                scale: s,
            });
            if f.heft != Heft::Boss {
                orbit.riders.push_back(e);
                if orbit.riders.len() > ORBIT_RIDERS {
                    // the oldest has worn down to dust, which is what the sheet is made of
                    if let Some(old) = orbit.riders.pop_front() {
                        if let Ok(mut c) = commands.get_entity(old) {
                            c.despawn();
                        }
                    }
                }
            }
        }
    }

    for (mut r, mut tf) in &mut riders {
        tf.translation = orbit.at(r.slot, planet.radius);
        r.turn += r.rate * dt;
        tf.rotation = Quat::from_axis_angle(r.axis, r.rate * dt) * tf.rotation;
        tf.scale = tf.scale.lerp(Vec3::splat(r.scale), 0.1);
    }

    for (mut g, mut tf) in &mut guests {
        let (r, a) = (g.slot.far.hypot(g.slot.lift), g.slot.lift.atan2(g.slot.far));
        let (r, a) = (r + (ORBIT_FAR + 0.12 - r) * (1.0 - (-0.08 * dt).exp()), a * (-0.045 * dt).exp());
        (g.slot.far, g.slot.lift) = (r * a.cos(), r * a.sin());
        let was = tf.translation.normalize_or(Vec3::Y);
        tf.translation = orbit.at(g.slot, planet.radius);
        // (his feet stay down, and he is in no hurry to turn round)
        let up = tf.translation.normalize_or(Vec3::Y);
        tf.rotation = Quat::from_axis_angle(up, 0.02 * dt) * Quat::from_rotation_arc(was, up) * tf.rotation;
    }

    for (mut tf, mut vis) in &mut dust {
        let (u, v) = orbit.hands();
        tf.rotation = Quat::from_mat3(&Mat3::from_cols(u, orbit.axis, -v));
        tf.scale = Vec3::splat(planet.radius);
        vis.set_if_neq(if orbit.count > 0 { Visibility::Visible } else { Visibility::Hidden });
    }
}

/// Stain the dust with what has gone up since the last look (twice a second is plenty).
pub fn stain(time: Res<Time<Real>>, mut orbit: ResMut<Orbit>, mut meshes: ResMut<Assets<Mesh>>, bits: Option<Res<Bits>>, mut next: Local<f32>) {
    let now = time.elapsed_secs();
    if !orbit.stained || now < *next {
        return;
    }
    *next = now + 0.5;
    orbit.stained = false;
    let dim = bits.map_or(1.0, |b| 0.4 + 0.6 * b.dim);
    let Some(mesh) = meshes.get_mut(&orbit.sheet) else { return };
    let Some(VertexAttributeValues::Float32x4(col)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) else { return };
    for (i, c) in col.iter_mut().enumerate() {
        let (band, seg) = (i / (SEGS + 1), i % (SEGS + 1));
        // a row between two bands takes from both
        let at = |b: isize| -> (Vec3, f32) {
            if b < 0 || b as usize >= ORBIT_BANDS {
                return (Vec3::ZERO, 0.0);
            }
            let b = orbit.bands[b as usize];
            let full = b.n as f32 / ORBIT_PER_BAND as f32;
            (b.tint, (full / (full + 0.8) * 1.5).min(1.0))
        };
        let ((ta, aa), (tb, ab)) = (at(band as isize - 1), at(band as isize));
        let a = (aa + ab) * 0.5;
        let tint = if aa + ab > 0.0 { (ta * aa + tb * ab) / (aa + ab) } else { Vec3::ONE };
        // dust is mostly dust: the weapon only stains it
        let tone = (bits::CREAM * 0.55 + tint * 0.75) * dim;
        *c = [tone.x, tone.y, tone.z, a * grain(band, seg) * ORBIT_DUST_ALPHA];
    }
}

const SEGS: usize = 192;

/// Streaks round the ring: the same for every ring, so it never boils.
fn grain(band: usize, seg: usize) -> f32 {
    let h = |x: u32| {
        let x = x.wrapping_mul(0x9E37_79B9) ^ (x >> 13);
        ((x.wrapping_mul(0x85EB_CA6B) >> 12) & 0xFFF) as f32 / 4095.0
    };
    let row = 0.55 + 0.45 * h(band as u32 * 31 + 7);
    let a = (seg % SEGS) as f32 / SEGS as f32 * std::f32::consts::TAU;
    let p = h(band as u32 * 17 + 3) * 6.283;
    let wave = 0.5 + 0.28 * (a * 3.0 + p).sin() + 0.22 * (a * 7.0 - p * 2.0).sin();
    (row * (0.45 + 0.55 * wave)).clamp(0.0, 1.0)
}

/// The sheet: `ORBIT_BANDS` bands between the ring's edges, flat in its own plane (y = axis),
/// measured in planet radii.
fn dust_mesh() -> Mesh {
    let (mut pos, mut nrm, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for row in 0..=ORBIT_BANDS {
        let r = ORBIT_NEAR + (ORBIT_FAR - ORBIT_NEAR) * row as f32 / ORBIT_BANDS as f32;
        for seg in 0..=SEGS {
            let a = seg as f32 / SEGS as f32 * std::f32::consts::TAU;
            pos.push([a.cos() * r, 0.0, -a.sin() * r]);
            nrm.push([0.0, 1.0, 0.0]);
            col.push([1.0, 1.0, 1.0, 0.0]);
        }
    }
    let w = SEGS as u32 + 1;
    for row in 0..ORBIT_BANDS as u32 {
        for seg in 0..SEGS as u32 {
            let a = row * w + seg;
            idx.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
        }
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_indices(Indices::U32(idx));
    m
}

/// A body as it looks from eighty metres: the same shape and colours in a few hundred triangles.
/// Every vertex falls into a box of a coarse grid and each box becomes one vertex.
fn far_mesh(src: &Mesh, cells: f32) -> Option<Mesh> {
    let Some(VertexAttributeValues::Float32x3(pos)) = src.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let col = match src.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(c)) => Some(c),
        _ => None,
    };
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for p in pos {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    let cell = ((hi - lo).max_element() / cells).max(1e-4);
    let mut boxes: HashMap<[i32; 3], u32> = HashMap::new();
    let mut sums: Vec<(Vec3, Vec4, f32)> = Vec::new();
    let home: Vec<u32> = pos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let p = Vec3::from(*p);
            let g = ((p - lo) / cell).floor();
            let b = *boxes.entry([g.x as i32, g.y as i32, g.z as i32]).or_insert_with(|| {
                sums.push((Vec3::ZERO, Vec4::ZERO, 0.0));
                sums.len() as u32 - 1
            });
            let s = &mut sums[b as usize];
            s.0 += p;
            s.1 += col.map_or(Vec4::ONE, |c| Vec4::from(c[i]));
            s.2 += 1.0;
            b
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut tri = |a: usize, b: usize, c: usize| {
        let t = [home[a], home[b], home[c]];
        let mut key = t;
        key.sort_unstable();
        if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] && seen.insert(key) {
            idx.extend(t);
        }
    };
    match src.indices() {
        Some(Indices::U32(i)) => i.chunks_exact(3).for_each(|t| tri(t[0] as usize, t[1] as usize, t[2] as usize)),
        Some(Indices::U16(i)) => i.chunks_exact(3).for_each(|t| tri(t[0] as usize, t[1] as usize, t[2] as usize)),
        None => (0..pos.len() / 3).for_each(|t| tri(t * 3, t * 3 + 1, t * 3 + 2)),
    }
    if idx.is_empty() {
        return None;
    }
    let at: Vec<Vec3> = sums.iter().map(|s| s.0 / s.2).collect();
    let mut nrm = vec![Vec3::ZERO; at.len()];
    for t in idx.chunks_exact(3) {
        let (a, b, c) = (at[t[0] as usize], at[t[1] as usize], at[t[2] as usize]);
        let n = (b - a).cross(c - a);
        t.iter().for_each(|i| nrm[*i as usize] += n);
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, at.iter().map(|p| p.to_array()).collect::<Vec<_>>());
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm.iter().map(|n| n.normalize_or(Vec3::Y).to_array()).collect::<Vec<_>>());
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, sums.iter().map(|s| (s.1 / s.2).to_array()).collect::<Vec<_>>());
    m.insert_indices(Indices::U32(idx));
    Some(m)
}

/// Rules-check: from any point of any world, hit from any side, a body never passes through the
/// ground, is out of the way quickly, and ends in its own place in the ring.
pub fn self_check() -> Result<(), String> {
    use crate::content::planets::PlanetKind;
    let mut rng = rand::thread_rng();
    for kind in PlanetKind::ALL {
        let planet = CurrentPlanet::from_kind(kind);
        let mut orbit = Orbit::round(&planet);
        for up in sphere::fib_sphere(160) {
            let (t, b) = sphere::tangent_frame(up);
            let a = rng.gen_range(0.0..std::f32::consts::TAU);
            let knock = t * a.cos() + b * a.sin();
            let way = show(knock, up, Some(t), &mut rng);
            if !(way.is_finite() && way.dot(up) > 0.0) {
                return Err(format!("a body knocked {knock:.2} leaves along {way:.2}: into the ground"));
            }
            if way.dot(t) < -0.05 {
                return Err("a body flew back through the camera".into());
            }
            let slot = orbit.book(way, Heft::Crowd, bits::GOLD, &mut rng);
            let f = Flier {
                wait: 0.0, hold: 0.0, held: 0.0, age: 0.0,
                from: planet.surface_point(up) + up * 0.6,
                up, way, speed: ORBIT_SPEED[0], pose: Quat::IDENTITY, scale: 1.0, heft: Heft::Crowd,
                tint: bits::GOLD, body: bits::CREAM, crit: false, slot, puffed: 0.0, twinkled: false,
            };
            for i in 0..=140 {
                let a = i as f32 * 0.05;
                let p = path(&f, a, orbit.at(slot, planet.radius), &planet);
                let (d, r) = (p.normalize(), p.length());
                if a > 0.25 && r < planet.surface(d) + 0.4 {
                    return Err(format!("{kind:?}: a body is {:.1} m under the ground {a:.2}s after it was hit", planet.surface(d) - r));
                }
                // (over where it stood: a mesa it is passing over may be most of that high)
                if (a - 1.0).abs() < 1e-3 && r < planet.surface(up) + 9.0 {
                    return Err(format!("{kind:?}: a second after the hit a body is only {:.1} m up", r - planet.surface(up)));
                }
            }
        }
        if orbit.count != 160 || orbit.bands.iter().map(|b| b.n).sum::<u32>() != 160 {
            return Err(format!("{} bodies went up, 160 were hit", orbit.count));
        }
    }
    // the far copy keeps the shape and drops the weight
    let ball = Mesh::from(Sphere::new(1.0).mesh().uv(48, 32));
    let small = far_mesh(&ball, 9.0).ok_or("a ball has no far copy")?;
    let (n0, n1) = (ball.count_vertices(), small.count_vertices());
    if n1 * 3 > n0 || n1 < 60 {
        return Err(format!("the far copy of a {n0}-vertex ball has {n1} vertices"));
    }
    Ok(())
}
