//! Drops and pickups: XP gems, gold, food, powerups, silver — with magnet
//! attraction and over-cap gem merging.

use crate::bits::{self, Bits, CREAM};
use crate::config::*;
use crate::fx;
use crate::meshkit::{at, MeshData};
use crate::messages::*;
use crate::planet::{CurrentPlanet, StageScoped};
use crate::player::Player;
use crate::run::{PlayerState, PowerupKind, RunState};
use bevy::prelude::*;
use rand::Rng;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PickupKind {
    Xp(f32),
    Gold(u64),
    Silver(u64),
    Food,
    Powerup(PowerupKind),
    /// Gold that has fallen out of the sky (`events::stars`), in the shape it fell in.
    Star(u64),
}

#[derive(Component)]
pub struct Pickup {
    pub kind: PickupKind,
    pub dir: Vec3,
    pub flying: bool,
    pub speed: f32,
    pub bob: f32,
    /// Who this pickup is flying to. LATCHED: with two attractors a gem released between
    /// them would re-pick the nearest every frame and stall in the middle.
    pub target: Option<Entity>,
    /// Seconds it has lain untouched (Tome of the Horizon waits this out). HOST only.
    pub idle: f32,
    /// Flying home from over the horizon (Tome of the Horizon): it travels ALONG the
    /// surface — `dir` moves with it — since a straight line would cut through the planet.
    pub arc: bool,
    /// Seconds since it came out of whatever had it, and how far out it was thrown (metres).
    pub age: f32,
    pub hop: f32,
    /// Where it was drawn last frame: what it streaks away from when it is pulled.
    pub was: Vec3,
}

impl Pickup {
    pub fn new(kind: PickupKind, dir: Vec3, bob: f32) -> Self {
        Self { kind, dir, flying: false, speed: 0.0, bob, target: None, idle: 0.0, arc: false, age: 0.0, hop: 0.9, was: Vec3::ZERO }
    }

    /// Still on its way out of the body it dropped from: nobody can have it yet.
    pub fn popping(&self) -> bool {
        self.age < LOOT_POP_SECS * 0.55
    }

    /// One frame of lying about: it is thrown out, bounces once, and then turns and bobs where
    /// it came to rest. The host and a client both draw it with this.
    pub fn rest(&mut self, planet: &CurrentPlanet, t: f32, dt: f32) -> (Vec3, Quat) {
        self.age += dt;
        let up = self.dir;
        let k = (self.age / LOOT_POP_SECS).min(1.0);
        // `bob` is also the way it was thrown
        let (tx, bx) = crate::sphere::tangent_frame(up);
        let back = -(tx * self.bob.cos() + bx * self.bob.sin());
        let left = self.hop * (1.0 - k * (2.0 - k));
        let d = crate::sphere::offset_dir(up, back, left, planet.radius);
        // one good hop, and a small one
        const FIRST: f32 = 0.66;
        let hop = if k < FIRST {
            let f = k / FIRST;
            (0.8 + 0.6 * self.hop) * 4.0 * f * (1.0 - f)
        } else {
            let f = (k - FIRST) / (1.0 - FIRST);
            0.34 * 4.0 * f * (1.0 - f)
        };
        let settled = ((self.age - LOOT_POP_SECS) / 0.4).clamp(0.0, 1.0);
        let float = 0.42 + ((t * 2.0 + self.bob).sin() * 0.08) * settled;
        let pos = planet.surface_point(d) + d * (float + hop);
        self.was = pos;
        // it tumbles in the air and spins on the ground
        let turn = t * 1.9 + self.bob + (1.0 - k) * 9.0;
        let rot = crate::sphere::frame_quat(d, tx) * Quat::from_rotation_y(turn) * Quat::from_rotation_x((1.0 - k) * 2.4);
        (pos, rot)
    }

    /// Something has hold of it: it draws back a little first, and then it comes.
    pub fn pull(&mut self) {
        if !self.flying {
            self.flying = true;
            self.speed = LOOT_RECOIL;
        }
    }

    /// Tome of the Horizon calls this gem home: it lifts off along the surface.
    pub fn call_home(&mut self) {
        self.flying = true;
        self.arc = true;
        self.speed = HORIZON_FLY_START;
    }

    /// Its caller went down or left before it arrived: it lies where it got to, anybody's
    /// again, and waits out the horizon from scratch.
    pub fn settle(&mut self, dir: Vec3) {
        self.dir = dir;
        self.flying = false;
        self.arc = false;
        self.speed = 0.0;
        self.idle = 0.0;
        self.target = None;
    }

    /// One frame of the flight home to the astronaut over surface point `to`, returning
    /// where the gem is drawn. The host and a client both fly it with this, so they draw one
    /// flight; within HORIZON_HANDOFF_ARC `arc` clears and `magnet_step` takes it in.
    pub fn fly_home(&mut self, to: Vec3, dt: f32, planet: &CurrentPlanet) -> Vec3 {
        self.speed = (self.speed + HORIZON_FLY_ACCEL * dt).min(HORIZON_FLY_SPEED);
        let mut dir = self.dir;
        let at = horizon_flight(&mut dir, to, self.speed.max(0.0) * dt, planet.radius, planet);
        self.was = planet.surface_point(self.dir) + self.dir * 0.4;
        self.dir = dir;
        if crate::sphere::arc_dist(self.dir, to, planet.radius) < HORIZON_HANDOFF_ARC {
            self.arc = false;
        }
        at
    }

    /// One frame of the ordinary magnet flight from `at` straight at `pos`.
    pub fn magnet_step(&mut self, at: Vec3, pos: Vec3, dt: f32) -> Vec3 {
        self.speed = (self.speed + 60.0 * dt).min(PICKUP_FLY_SPEED * 1.8);
        self.was = at;
        at + (pos - at).normalize_or_zero() * self.speed * dt
    }
}

/// HOST: this gem was called home from over the horizon by player `.0` (Tome of the
/// Horizon). `netenemy::stream_pickups` announces it, so a client draws the same flight, and
/// announces where it settled if the host takes it off again (its caller went down).
#[derive(Component, Clone, Copy)]
pub struct HorizonBound(pub u8);

/// HOST: Silver one of The Static's ghosts dropped — what Tome of Static pays on
/// (`RunState::static_silver_found`), tagged where it drops so neither a pot broken during
/// The Static nor a ghost coin picked up after it ends is misread.
#[derive(Component)]
pub struct StaticSilver;

/// One frame of a horizon flight: move `dir` along the surface toward `to` by `step` metres
/// on a planet of `radius`, and return where the gem is drawn — lifted off the ground in the
/// middle of a long flight, settling as it arrives. An exact antipode has no unique great
/// circle, so that one sets off along any tangent.
pub fn horizon_flight(dir: &mut Vec3, to: Vec3, step: f32, radius: f32, planet: &CurrentPlanet) -> Vec3 {
    let angle = step / radius.max(1.0);
    let next = crate::sphere::step_toward(*dir, to, angle);
    *dir = if next == *dir && dir.dot(to) < 0.0 {
        crate::sphere::offset_dir(*dir, crate::sphere::tangent_frame(*dir).0, step, radius)
    } else {
        next
    };
    let left = crate::sphere::arc_dist(*dir, to, radius);
    let lift = (left * 0.15).min(HORIZON_FLY_LIFT);
    planet.surface_point(*dir) + *dir * (0.35 + lift)
}

#[derive(Resource)]
pub struct PickupAssets {
    gem: Handle<Mesh>,
    pub gem_mat: Handle<StandardMaterial>,
    pub big_gem_mat: Handle<StandardMaterial>,
    /// §8 Farside: the same gems burning brighter (`daynight::farside_gems` swaps them in).
    pub gem_far_mat: Handle<StandardMaterial>,
    pub big_gem_far_mat: Handle<StandardMaterial>,
    coin: Handle<Mesh>,
    /// What is left of a star that fell (`events::stars`): gold, and a good deal of it.
    shard: Handle<Mesh>,
    silver: Handle<Mesh>,
    food: Handle<Mesh>,
    power: [Handle<Mesh>; 3],
    /// Everything but the gems wears its own paint.
    paint: Handle<StandardMaterial>,
}

/// The colour of a pickup's light: its streak, its glint and the beam over it.
pub fn light_of(kind: PickupKind) -> Vec3 {
    match kind {
        PickupKind::Xp(v) if v >= BIG_GEM_XP => Vec3::new(0.16, 0.62, 1.6),
        PickupKind::Xp(_) => Vec3::new(0.16, 1.45, 0.34),
        PickupKind::Gold(_) | PickupKind::Star(_) => Vec3::new(1.7, 1.05, 0.14),
        PickupKind::Silver(_) => Vec3::new(0.85, 1.15, 1.6),
        PickupKind::Food => Vec3::new(1.6, 0.62, 0.90),
        PickupKind::Powerup(PowerupKind::Damage2x) => Vec3::new(1.05, 0.42, 1.75),
        PickupKind::Powerup(PowerupKind::Magnet) => Vec3::new(0.14, 1.35, 1.15),
        PickupKind::Powerup(PowerupKind::Speed) => Vec3::new(1.55, 1.40, 0.22),
    }
}

impl PickupAssets {
    /// What `kind` is drawn as, on any machine: mesh, material, size.
    pub fn look(&self, kind: PickupKind) -> (Handle<Mesh>, Handle<StandardMaterial>, f32) {
        match kind {
            PickupKind::Xp(v) if v >= BIG_GEM_XP => (self.gem.clone(), self.big_gem_mat.clone(), 1.6),
            PickupKind::Xp(_) => (self.gem.clone(), self.gem_mat.clone(), 1.0),
            PickupKind::Star(_) => (self.shard.clone(), self.paint.clone(), 1.25),
            PickupKind::Gold(_) => (self.coin.clone(), self.paint.clone(), 1.0),
            PickupKind::Silver(_) => (self.silver.clone(), self.paint.clone(), 1.12),
            PickupKind::Food => (self.food.clone(), self.paint.clone(), 1.0),
            PickupKind::Powerup(k) => (self.power[k as usize].clone(), self.paint.clone(), 1.0),
        }
    }

    /// One of everything, as it is drawn (`curtain.rs` shows it to the renderer beforehand).
    pub fn shelf(&self) -> [(&Handle<Mesh>, &Handle<StandardMaterial>); 7] {
        [
            (&self.gem, &self.gem_mat),
            (&self.gem, &self.gem_far_mat),
            (&self.coin, &self.paint),
            (&self.shard, &self.paint),
            (&self.silver, &self.paint),
            (&self.food, &self.paint),
            (&self.power[0], &self.paint),
        ]
    }
}

/// Loot makes its own light, so it cannot catch any: the shading is painted on, from above.
/// (Never from the side. It turns.)
fn shade(m: &mut MeshData, from: usize) {
    m.paint_since(from, |_, n, c| c * (0.78 + 0.34 * (n.y * 2.2).clamp(-1.0, 1.0)));
}

/// A six-sided crystal. White, for its material to colour: each face is cut to its own
/// brightness, so it flashes as it turns.
fn gem_mesh() -> Mesh {
    let mut m = MeshData::new();
    let ring = |y: f32, r: f32, i: usize| {
        let a = i as f32 / 6.0 * std::f32::consts::TAU;
        Vec3::new(a.cos() * r, y, a.sin() * r)
    };
    let (top, foot) = (Vec3::Y * 0.36, Vec3::Y * -0.36);
    let cut = [1.0, 0.62, 1.55, 0.74, 0.92, 0.52];
    for i in 0..6 {
        let j = i + 1;
        let (a, b, c, d) = (ring(0.11, 0.205, i), ring(0.11, 0.205, j), ring(-0.10, 0.185, i), ring(-0.10, 0.185, j));
        let grey = |k: f32| Color::linear_rgb(k, k, k);
        m.add_facet([a, top, b], grey(cut[i] * 1.25));
        m.add_quad([c, a, b, d], grey(cut[(i + 2) % 6] * 0.95));
        m.add_facet([c, d, foot], grey(cut[(i + 4) % 6] * 0.70));
    }
    m.build()
}

/// Standing on its edge, a raised rim round `mark` stamped into both faces.
fn coin_mesh(gold: Color, pale: Color, stamp: &[Vec2]) -> Mesh {
    let mut m = MeshData::new();
    let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    m.add_lathe(
        &[(0.0, -0.030), (0.185, -0.030), (0.195, -0.050), (0.232, -0.046), (0.245, 0.0), (0.232, 0.046), (0.195, 0.050), (0.185, 0.030), (0.0, 0.030)],
        20,
        Transform::from_rotation(flat),
        gold,
    );
    let rim = crate::bits::lin(pale);
    m.paint_since(0, |p, _, c| if Vec2::new(p.x, p.y).length() > 0.19 { rim } else { c });
    m.add_extrude(stamp, 0.092, 0.010, Transform::IDENTITY, pale);
    shade(&mut m, 0);
    m.build()
}

fn star(points: usize, out: f32, inner: f32) -> Vec<Vec2> {
    (0..points * 2)
        .map(|i| {
            let a = std::f32::consts::FRAC_PI_2 + i as f32 / (points * 2) as f32 * std::f32::consts::TAU;
            Vec2::from_angle(a) * if i % 2 == 0 { out } else { inner }
        })
        .collect()
}

/// A new moon, horns to the right.
fn crescent(r: f32) -> Vec<Vec2> {
    let arc = |c: f32, r: f32, a0: f32, a1: f32| (0..=10).map(move |i| Vec2::new(c, 0.0) + Vec2::from_angle(a0 + (a1 - a0) * i as f32 / 10.0) * r);
    let (a, b) = (0.95, 1.52);
    arc(0.0, r, a, std::f32::consts::TAU - a).chain(arc(r * 0.53, r * 0.815, std::f32::consts::TAU - b, b).skip(1).take(9)).collect()
}

/// A pink iced doughnut, because he has been in space for a very long time.
fn food_mesh() -> Mesh {
    let mut m = MeshData::new();
    m.add_torus(0.20, 0.112, 26, 12, Transform::IDENTITY, Color::srgb(0.86, 0.58, 0.30));
    let ice = m.mark();
    m.add_torus(0.20, 0.122, 30, 12, Transform::IDENTITY, Color::srgb(1.0, 0.56, 0.76));
    // icing covers the top and runs a little way down
    m.deform_since(ice, |p| {
        let a = p.z.atan2(p.x);
        let edge = -0.004 + 0.030 * (a * 7.0).sin();
        if p.y < edge {
            let mid = Vec3::new(a.cos() * 0.20, 0.0, a.sin() * 0.20);
            mid + (p - mid) * 0.80
        } else {
            p
        }
    });
    for i in 0..15 {
        let (a, r) = (i as f32 * 2.399, 0.20 + 0.062 * (i as f32 * 1.7).sin());
        let y = (0.122f32.powi(2) - (r - 0.20f32).powi(2)).max(0.0).sqrt() + 0.004;
        let c = [Color::srgb(1.0, 0.95, 0.45), Color::srgb(0.45, 0.85, 1.0), Color::WHITE, Color::srgb(0.55, 1.0, 0.55)][i % 4];
        m.add_box(Vec3::new(0.052, 0.018, 0.018), at(Vec3::new(a.cos() * r, y, a.sin() * r)).with_rotation(Quat::from_rotation_y(i as f32 * 1.9)), c);
    }
    // tipped up, so that it shows you the good side as it turns
    let mut out = MeshData::new();
    out.append(&m, Transform::from_rotation(Quat::from_rotation_x(1.05)));
    shade(&mut out, 0);
    out.build()
}

/// What a powerup does, floating inside a little ring of its own.
fn power_mesh(kind: PowerupKind) -> Mesh {
    use std::f32::consts::{PI, TAU};
    let c = light_of(PickupKind::Powerup(kind));
    let body = Color::linear_rgb(c.x * 0.72, c.y * 0.72, c.z * 0.72);
    let white = Color::srgb(1.0, 0.98, 0.94);
    let mut m = MeshData::new();
    match kind {
        PowerupKind::Magnet => {
            let bend: Vec<Vec3> = (0..=12).map(|i| PI + PI * i as f32 / 12.0).map(|a| Vec3::new(a.cos() * 0.17, a.sin() * 0.17 - 0.03, 0.0)).collect();
            let mut path = vec![Vec3::new(-0.17, 0.10, 0.0)];
            path.extend(&bend);
            path.push(Vec3::new(0.17, 0.10, 0.0));
            m.add_tube(&path, &vec![0.078; path.len()], 10, Transform::IDENTITY, body);
            for s in [-1.0, 1.0] {
                m.add_cylinder(0.082, 0.13, 14, at(Vec3::new(0.17 * s, 0.165, 0.0)), white);
                // and it is working
                for k in 0..2 {
                    let y = 0.30 + 0.075 * k as f32;
                    let w = 0.055 - 0.014 * k as f32;
                    m.add_tube(&[Vec3::new(0.17 * s - w, y, 0.0), Vec3::new(0.17 * s, y + 0.028, 0.0), Vec3::new(0.17 * s + w, y, 0.0)], &[0.010, 0.014, 0.010], 6, Transform::IDENTITY, white);
                }
            }
        }
        PowerupKind::Speed => {
            // a bolt with somewhere to be
            let bolt = [Vec2::new(0.09, 0.36), Vec2::new(-0.17, -0.03), Vec2::new(-0.035, -0.03), Vec2::new(-0.09, -0.36), Vec2::new(0.18, 0.075), Vec2::new(0.045, 0.075), Vec2::new(0.19, 0.36)];
            m.add_extrude(&bolt, 0.13, 0.022, Transform::from_rotation(Quat::from_rotation_z(-0.14)), body);
        }
        PowerupKind::Damage2x => {
            // two wrenches, crossed: it reads the same from behind (a "2x" does not)
            for s in [-1.0f32, 1.0] {
                let lean = at(Vec3::new(0.0, 0.0, 0.055 * s)).with_rotation(Quat::from_rotation_z(0.72 * s));
                m.add_capsule(0.050, 0.40, lean, body);
                let jaw: Vec<Vec3> = (0..=10).map(|i| PI * 0.78 + PI * 1.44 * i as f32 / 10.0).map(|a| Vec3::new(a.cos() * 0.092, 0.315 + a.sin() * 0.092, 0.0)).collect();
                m.add_tube(&jaw, &vec![0.046; jaw.len()], 8, lean, white);
                m.add_torus(0.062, 0.036, 14, 8, lean * at(Vec3::new(0.0, -0.27, 0.0)).with_rotation(Quat::from_rotation_x(PI * 0.5)), white);
            }
        }
    }
    let tip = Quat::from_rotation_z(0.36) * Quat::from_rotation_x(0.12);
    m.add_torus(0.52, 0.042, 40, 8, Transform::from_rotation(tip), Color::srgb(1.0, 0.84, 0.40));
    m.add_ellipsoid(Vec3::splat(0.085), 2, at(tip * (Quat::from_rotation_y(TAU * 0.11) * Vec3::X * 0.52)), white);
    shade(&mut m, 0);
    m.build()
}

pub fn setup_pickup_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let lit = |c: Color| StandardMaterial { base_color: c, unlit: true, ..default() };
    // unlit draws base colour only, so "brighter" is an over-white base the bloom catches
    let far = |c: Color| lit(Color::LinearRgba(c.to_linear() * FARSIDE_GEM_GLOW));
    let (small, big) = (Color::srgb(0.25, 1.0, 0.4), Color::srgb(0.3, 0.7, 1.0));
    commands.insert_resource(PickupAssets {
        gem: meshes.add(gem_mesh()),
        gem_mat: materials.add(lit(small)),
        big_gem_mat: materials.add(lit(big)),
        gem_far_mat: materials.add(far(small)),
        big_gem_far_mat: materials.add(far(big)),
        coin: meshes.add(coin_mesh(Color::srgb(1.0, 0.72, 0.13), Color::srgb(1.0, 0.92, 0.46), &star(5, 0.135, 0.060))),
        shard: meshes.add(crate::events::stars::shard_mesh()),
        silver: meshes.add(coin_mesh(Color::srgb(0.62, 0.74, 0.94), Color::srgb(0.93, 0.97, 1.0), &crescent(0.125))),
        food: meshes.add(food_mesh()),
        power: [PowerupKind::Damage2x, PowerupKind::Magnet, PowerupKind::Speed].map(|k| meshes.add(power_mesh(k))),
        paint: materials.add(lit(Color::WHITE)),
    });
}

pub fn spawn_pickup(
    commands: &mut Commands,
    assets: &PickupAssets,
    planet: &CurrentPlanet,
    dir: Vec3,
    kind: PickupKind,
) -> Entity {
    let far = rand::thread_rng().gen_range(0.35..1.3);
    toss_pickup(commands, assets, planet, dir, kind, far)
}

/// Throw one `far` metres out from `dir`, in any direction.
pub fn toss_pickup(
    commands: &mut Commands,
    assets: &PickupAssets,
    planet: &CurrentPlanet,
    dir: Vec3,
    kind: PickupKind,
    far: f32,
) -> Entity {
    let (t, b) = crate::sphere::tangent_frame(dir);
    let a = rand::thread_rng().gen_range(0.0..std::f32::consts::TAU);
    let dir = crate::sphere::offset_dir(dir, t * a.cos() + b * a.sin(), far, planet.radius);
    let mut p = Pickup::new(kind, dir, a);
    p.hop = far;
    let (mesh, mat, scale) = assets.look(kind);
    let (pos, rot) = p.rest(planet, 0.0, 0.0);
    commands
        .spawn((p, Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(pos).with_rotation(rot).with_scale(Vec3::splat(scale)), StageScoped))
        .id()
}

/// Attraction + collection — and Tome of the Horizon, which calls XP that has lain over its
/// holder's horizon long enough home across the planet.
#[allow(clippy::too_many_arguments)]
pub fn pickup_update(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    mut run: ResMut<RunState>,
    mut q_player: Query<(Entity, &Player, &mut PlayerState, &Transform, Has<crate::player::LocalPlayer>), Without<Pickup>>,
    mut q: Query<(Entity, &mut Pickup, &mut Transform, Has<HorizonBound>, Has<StaticSilver>), Without<Player>>,
    mut numbers: MessageWriter<NumberMsg>,
    mut sfx: MessageWriter<SfxMsg>,
    mut banners: MessageWriter<BannerMsg>,
    mut grants: MessageWriter<crate::net::GrantOut>,
    q_ids: Query<&crate::player::PlayerId>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let t_now = time.elapsed_secs();

    // (1) Snapshot every attractor BEFORE touching the pickup query (B0001), with a
    // PER-PLAYER range — the Magnet powerup multiplies it 40x, so a shared range would
    // let one player's powerup vacuum the planet into someone else's pocket.
    struct Attractor {
        entity: Entity,
        pid: u8,
        pos: Vec3,
        dir: Vec3,
        range: f32,
        /// Tome of the Horizon: seconds XP must lie over this astronaut's horizon before it
        /// flies home. None without the tome.
        horizon_wait: Option<f32>,
        is_local: bool,
    }
    let attractors: Vec<Attractor> = q_player
        .iter()
        .filter(|(_, _, ps, _, _)| !ps.dead)
        .map(|(e, pl, ps, tf, is_local)| Attractor {
            entity: e,
            pid: q_ids.get(e).map(|id| id.0).unwrap_or(0),
            pos: tf.translation,
            dir: pl.dir,
            range: ps.pickup_range(),
            horizon_wait: (ps.stats.horizon_collect > 0.0).then(|| 1.0 / ps.stats.horizon_collect),
            is_local,
        })
        .collect();
    let horizon = attractors.iter().any(|a| a.horizon_wait.is_some());

    // (2) Move pickups and record what got collected — resolve ownership PER PICKUP so a
    // gem inside 0.8m of two astronauts is granted (and despawned) exactly once.
    let mut collected: Vec<(Entity, PickupKind, Vec3, bool, bool)> = Vec::new();
    let mut glints = 0;

    for (e, mut p, mut tf, called_home, from_static) in &mut q {
        let cur = p
            .target
            .and_then(|t| attractors.iter().find(|a| a.entity == t));
        if cur.is_none() && called_home {
            // its caller went down or left before it arrived: it settles where it got to,
            // and the call is withdrawn so the clients stop flying it too
            let dir = p.dir;
            p.settle(dir);
            commands.entity(e).remove::<HorizonBound>();
        }
        let mut target = match cur {
            Some(a) => Some(a),
            None => attractors
                .iter()
                .filter(|a| !p.popping() && tf.translation.distance(a.pos) < a.range)
                .min_by(|a, b| {
                    tf.translation
                        .distance(a.pos)
                        .total_cmp(&tf.translation.distance(b.pos))
                }),
        };
        // Tome of the Horizon: XP nobody is reaching for, lying over the horizon of a holder
        // for long enough, is called home to the nearest such holder.
        if target.is_none() && horizon && matches!(p.kind, PickupKind::Xp(_)) {
            p.idle += dt;
            let called = attractors
                .iter()
                .filter(|a| a.horizon_wait.is_some_and(|w| p.idle >= w))
                .map(|a| (a, crate::sphere::arc_dist(p.dir, a.dir, planet.radius)))
                .filter(|(_, arc)| *arc > HORIZON_ARC)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(a, _)| a);
            if let Some(a) = called {
                p.call_home();
                commands.entity(e).try_insert(HorizonBound(a.pid));
                target = Some(a);
            }
        }
        if let Some(a) = target {
            p.pull();
            p.target = Some(a.entity);
            if p.arc {
                // home along the surface; the last stretch is the ordinary magnet flight
                tf.translation = p.fly_home(a.dir, dt, &planet);
                continue;
            }
            tf.translation = p.magnet_step(tf.translation, a.pos, dt);
            if tf.translation.distance(a.pos) < 0.8 {
                collected.push((a.entity, p.kind, a.pos, a.is_local, from_static));
                // unconditional: everyone should see a teammate's pop
                glints += 1;
                got(&mut commands, p.kind, a.pos, a.dir, glints);
                commands.entity(e).despawn();
                continue;
            }
        } else {
            (tf.translation, tf.rotation) = p.rest(&planet, t_now, dt);
        }
    }

    // (3) Grant. XP is a SHARED pool on an individual curve (each player's own xp_gain and
    // level thresholds still apply); gold, food and powerups belong to the collector.
    for (collector, kind, pos, is_local, from_static) in collected {
        // (in his pocket a star is gold like any other)
        let kind = if let PickupKind::Star(g) = kind { PickupKind::Gold(g) } else { kind };
        if let PickupKind::Xp(v) = kind {
            for (_, _, mut ps, _, _) in &mut q_player {
                if !ps.dead {
                    ps.gain_xp(v);
                }
            }
            // Every client applies the same grant to its own PlayerState, which is what
            // keeps card picks local while the pool stays shared.
            grants.write(crate::net::GrantOut::Xp(v));
            if is_local {
                sfx.write(SfxMsg(Sfx::Pickup));
            }
            continue;
        }
        // Gold goes over the wire AFTER the collector's Gold gain: the joiner adds what it
        // is told, so a raw amount would silently drop its Golden Antennas and Signal Flare.
        let mut granted = kind;
        if let Ok((_, _, mut ps, _, _)) = q_player.get_mut(collector) {
            if let PickupKind::Gold(g) = kind {
                granted = PickupKind::Gold((g as f32 * ps.stats.gold_gain).round() as u64);
            }
            collect(&mut run, &mut ps, kind, from_static, pos, is_local, &mut numbers, &mut sfx, &mut banners);
        }
        if !is_local {
            // loot picked up by a REMOTE astronaut has to reach that player's machine
            if let Ok(pid) = q_ids.get(collector) {
                grants.write(crate::net::GrantOut::Loot(pid.0, granted));
            }
        }
    }
}

/// It is somebody's now: a wink of its colour where they caught it, and rather more for the
/// things worth stopping for. (`nth` this frame: a vacuumed planet is not a hundred flashes.)
pub fn got(commands: &mut Commands, kind: PickupKind, at: Vec3, up: Vec3, nth: u32) {
    let col = light_of(kind);
    match kind {
        PickupKind::Powerup(_) | PickupKind::Food => fx::draw(commands, move |b| {
            b.ring(at - up * 0.7, up, 2.6, 0.42, 0.12, col);
            b.cheer(at, up, 9, 5.5, col.min(Vec3::ONE));
            b.glint(at, 1.3, 0.26, col * 2.0);
        }),
        _ if nth <= 5 => fx::draw(commands, move |b| {
            let mut rng = rand::thread_rng();
            let side = Vec3::new(rng.gen_range(-0.4..0.4), rng.gen_range(-0.4..0.4), rng.gen_range(-0.4..0.4));
            b.glint(at + side + up * 0.15, rng.gen_range(0.42..0.62), 0.16, col * 1.9);
        }),
        _ => {}
    }
}

/// Presentation, on every machine: how big loot is drawn. It grows out of whatever had it, and
/// what flies home past the lens, to him or to a teammate, never fills the picture.
pub fn loot_size(
    assets: Option<Res<PickupAssets>>,
    cam: Query<&Transform, With<crate::player::PlayerRig>>,
    mut q: Query<(&Pickup, &mut Transform), Without<crate::player::PlayerRig>>,
) {
    let (Some(assets), Ok(eye)) = (assets, cam.single()) else { return };
    for (p, mut tf) in &mut q {
        let grown = if p.flying { 1.0 } else { 0.25 + 0.75 * (p.age / 0.12).min(1.0) };
        let room = ((tf.translation.distance(eye.translation) - 0.9) / 3.2).clamp(0.02, 1.0);
        tf.scale = Vec3::splat(assets.look(p.kind).2 * grown * room);
    }
}

/// Presentation, on every machine: the light loot gives off. A pulled thing leaves a streak, a
/// powerup stands in a beam that can be seen from over the horizon, and anything lying in sight
/// winks now and then. After `bits::step`.
pub fn loot_light(
    time: Res<Time>,
    mut bits: ResMut<Bits>,
    cam: Query<&Transform, With<crate::player::PlayerRig>>,
    q: Query<(&Pickup, &Transform), Without<crate::player::PlayerRig>>,
) {
    let Ok(eye) = cam.single().map(|c| c.translation) else { return };
    let (t, dt) = (time.elapsed_secs_wrapped(), time.delta_secs());
    for (p, tf) in &q {
        let at = tf.translation;
        let col = light_of(p.kind);
        if p.flying {
            let step = at - p.was;
            if dt > 0.0 && step.length() > 0.02 {
                let tail = step / dt * 0.075;
                bits.ribbon([at, at - tail * 0.5, at - tail], 0.26 * tf.scale.x, col, 0.85);
            }
            continue;
        }
        if let PickupKind::Powerup(_) = p.kind {
            let foot = at - p.dir * 0.42;
            let k = (p.age * 2.0 - 0.6).clamp(0.0, 1.0);
            bits.shaft(foot, 17.0 * k, 0.62 + 0.05 * (t * 3.0 + p.bob).sin(), col, 0.55);
            bits.band(bits::Band { dir: p.dir, radius: 0.95 * k + 0.05, line: 0.07, inner: 0.5, col, alpha: 0.7, wash: 0.25, teeth: 0, turn: 0.0 });
            continue;
        }
        // on this side of the world, and near enough to make out
        if at.distance_squared(eye) > 34.0 * 34.0 || (eye - at).dot(p.dir) < 0.0 {
            continue;
        }
        let wait = 2.6 + (p.bob * 5.0).fract();
        if (t + p.bob * 7.0) % wait < dt {
            let c = if matches!(p.kind, PickupKind::Xp(_)) { col.lerp(CREAM, 0.4) } else { CREAM };
            bits.add(bits::Bit::new(bits::Shape::Glint, at + p.dir * 0.20 * tf.scale.x, p.dir, 0.34, 0.42, c * 2.0).spin(p.bob, 1.6).filler());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect(
    run: &mut RunState,
    ps: &mut PlayerState,
    kind: PickupKind,
    from_static: bool,
    pos: Vec3,
    is_local: bool,
    numbers: &mut MessageWriter<NumberMsg>,
    sfx: &mut MessageWriter<SfxMsg>,
    banners: &mut MessageWriter<BannerMsg>,
) {
    match kind {
        PickupKind::Xp(v) => {
            // shared-pool XP is granted by the caller across all players
            ps.gain_xp(v);
            if is_local {
                sfx.write(SfxMsg(Sfx::Pickup));
            }
        }
        PickupKind::Gold(g) | PickupKind::Star(g) => {
            let g = (g as f32 * ps.stats.gold_gain).round() as u64;
            ps.gold += g;
            run.gold_collected += g;
            if is_local {
                sfx.write(SfxMsg(Sfx::Coin));
            }
        }
        PickupKind::Silver(s) => {
            let s = (s as f32 * ps.stats.silver_gain).round() as u64;
            run.silver_run += s;
            // Tome of Static multiplies this total once, at banking (`director::silver_payout`):
            // per coin, a x1.3 on a 1-Silver ghost drop would round away to nothing
            if from_static {
                run.static_silver_found += s;
            }
            if is_local {
                sfx.write(SfxMsg(Sfx::Coin));
            }
        }
        PickupKind::Food => {
            let heal = ps.stats.max_hp * 0.2;
            ps.hp = (ps.hp + heal).min(ps.stats.max_hp);
            numbers.write(NumberMsg { pos, amount: heal, kind: NumKind::Heal });
            if is_local {
                sfx.write(SfxMsg(Sfx::Heal));
            }
        }
        PickupKind::Powerup(k) => {
            let (name, secs) = match k {
                PowerupKind::Damage2x => ("2x DAMAGE!", 20.0),
                PowerupKind::Magnet => ("MEGA MAGNET!", 12.0),
                PowerupKind::Speed => ("SPEED BOOST!", 15.0),
            };
            ps.powerups.retain(|(pk, _)| *pk != k);
            ps.powerups.push((k, secs));
            if is_local {
                banners.write(BannerMsg(name.into()));
            }
            if is_local {
                sfx.write(SfxMsg(Sfx::Boon));
            }
        }
    }
}

/// A pot, breaking.
pub fn smash(commands: &mut Commands, pos: Vec3) {
    let up = pos.normalize_or(Vec3::Y);
    fx::draw(commands, move |bits| {
        bits.shatter(pos, up, CREAM * 0.62, 9);
        bits.cheer(pos, up, 5, 4.5, bits::GOLD);
    });
}

/// Deaths drop loot.
pub fn kill_drops(
    mut commands: Commands,
    mut reader: MessageReader<KillMsg>,
    assets: Res<PickupAssets>,
    planet: Res<CurrentPlanet>,
    mut run: ResMut<RunState>,
) {
    let mut rng = rand::thread_rng();
    // §4 night reward: kills on the night side drop +25% Gold (pots are not kills)
    let sun = crate::daynight::Sun::of(&run);
    for msg in reader.read() {
        let gold = |n: u64, rng: &mut rand::rngs::ThreadRng| PickupKind::Gold(sun.kill_gold(msg.dir, n, rng));
        if msg.is_pot {
            run.pots_broken += 1;
            // pots: gold, sometimes silver or food
            let roll = rng.gen_range(0.0..1.0);
            if roll < 0.12 {
                spawn_pickup(&mut commands, &assets, &planet, msg.dir, PickupKind::Silver(rng.gen_range(1..3)));
            } else if roll < 0.24 {
                spawn_pickup(&mut commands, &assets, &planet, msg.dir, PickupKind::Food);
            } else {
                for _ in 0..rng.gen_range(1..4) {
                    spawn_pickup(&mut commands, &assets, &planet, msg.dir, PickupKind::Gold(rng.gen_range(2..7)));
                }
            }
            smash(&mut commands, msg.pos);
            continue;
        }

        run.kills += 1;

        if run.static_active || msg.kind == Some(crate::content::enemies::EnemyKind::Ghost) {
            // ghosts pay silver (tagged: Tome of Static pays on exactly these) — a Cursed-
            // Touched elite's mini-Static before the clock runs out too (§9)
            if rng.gen_bool(0.5) {
                let coin = spawn_pickup(&mut commands, &assets, &planet, msg.dir, PickupKind::Silver(1));
                commands.entity(coin).insert(StaticSilver);
            }
        } else if msg.xp > 0.0 {
            spawn_pickup(&mut commands, &assets, &planet, msg.dir, PickupKind::Xp(msg.xp));
        }

        if msg.elite {
            let more = elite_loot_mult(msg, &run);
            // §9: the loot grows with a Glitched elite's stack (two affixes and up: a
            // powerup for certain)
            let extra = msg.affixes.len().saturating_sub(1) as f32;
            let coins = (rng.gen_range(4..8) as f32 * more * (1.0 + AFFIX_LOOT_PER_EXTRA * extra)).round() as u32;
            for _ in 0..coins {
                let n = rng.gen_range(4..10);
                toss_pickup(&mut commands, &assets, &planet, msg.dir, gold(n, &mut rng), rng.gen_range(0.6..2.4));
            }
            if rng.gen_bool(((0.35 + AFFIX_POWERUP_PER_EXTRA * extra) * more).min(if extra > 0.0 { 1.0 } else { 0.95 }) as f64) {
                let kinds = [PowerupKind::Damage2x, PowerupKind::Magnet, PowerupKind::Speed];
                spawn_pickup(&mut commands, &assets, &planet, msg.dir, PickupKind::Powerup(kinds[rng.gen_range(0..3)]));
            }
        } else {
            if rng.gen_bool(0.07) {
                let n = rng.gen_range(1..4);
                spawn_pickup(&mut commands, &assets, &planet, msg.dir, gold(n, &mut rng));
            }
            if rng.gen_bool(0.012) {
                spawn_pickup(&mut commands, &assets, &planet, msg.dir, PickupKind::Food);
            }
            if rng.gen_bool(0.006) {
                let kinds = [PowerupKind::Damage2x, PowerupKind::Magnet, PowerupKind::Speed];
                spawn_pickup(&mut commands, &assets, &planet, msg.dir, PickupKind::Powerup(kinds[rng.gen_range(0..3)]));
            }
        }

        if msg.is_boss {
            for _ in 0..14 {
                let n = rng.gen_range(8..20);
                toss_pickup(&mut commands, &assets, &planet, msg.dir, gold(n, &mut rng), rng.gen_range(1.2..4.8));
            }
        }
    }
}

/// Tome of the Elite's multiplier on an elite kill's coins and powerup odds: the party's
/// best (`RunState::elite_loot`) for an elite of the horde, 1 for the boss and minibosses —
/// they share the elite loot table, but §7's tome is about elites ("big game"), and a boss's
/// payout is §3's to set.
pub fn elite_loot_mult(msg: &KillMsg, run: &RunState) -> f32 {
    if msg.elite && !msg.is_boss && !msg.is_miniboss {
        run.elite_loot.max(1.0)
    } else {
        1.0
    }
}

/// Keep the gem population under control: the gem that has lain longest gathers in those round
/// it, and there is one big one where a field of small ones was. What is on its way to somebody,
/// or has only just come out of whoever had it, is left alone (L68).
pub fn gem_merge(
    mut commands: Commands,
    q: Query<(Entity, &Pickup, Has<HorizonBound>)>,
    assets: Res<PickupAssets>,
    planet: Res<CurrentPlanet>,
) {
    let worth = |p: &Pickup| if let PickupKind::Xp(v) = p.kind { Some(v) } else { None };
    let total = q.iter().filter(|(_, p, _)| worth(p).is_some()).count();
    if total <= GEM_CAP {
        return;
    }
    let mut lying: Vec<(Entity, f32, Vec3, f32)> = q
        .iter()
        .filter(|(_, p, called)| !p.flying && !p.popping() && !called)
        .filter_map(|(e, p, _)| Some((e, worth(p)?, p.dir, p.age)))
        .collect();
    let Some(oldest) = lying.iter().max_by(|a, b| a.3.total_cmp(&b.3)).map(|g| g.2) else { return };
    let few = (total - GEM_CAP + 40).min(lying.len());
    if few < 2 {
        return;
    }
    if few < lying.len() {
        lying.select_nth_unstable_by(few - 1, |a, b| b.2.dot(oldest).total_cmp(&a.2.dot(oldest)));
    }
    let mut sum = 0.0;
    for (e, v, ..) in &lying[..few] {
        sum += v;
        commands.entity(*e).despawn();
    }
    spawn_pickup(&mut commands, &assets, &planet, oldest, PickupKind::Xp(sum));
}

/// Does a field of gems come together the way it should? (L68)
pub fn self_check() -> Result<(), String> {
    use bevy::ecs::system::RunSystemOnce;
    let field = |lying: usize, spoken_for: usize| {
        let mut w = World::new();
        w.insert_resource(CurrentPlanet::from_kind(crate::content::planets::PlanetKind::Moon));
        w.insert_resource(PickupAssets {
            gem: default(),
            gem_mat: default(),
            big_gem_mat: default(),
            gem_far_mat: default(),
            big_gem_far_mat: default(),
            coin: default(),
            shard: default(),
            silver: default(),
            food: default(),
            power: default(),
            paint: default(),
        });
        let gem = |dir: Vec3, age: f32| {
            let mut p = Pickup::new(PickupKind::Xp(1.0), dir, 0.0);
            p.age = age;
            p
        };
        for (i, dir) in crate::sphere::fib_sphere(lying).enumerate() {
            w.spawn(gem(dir, 10.0 + i as f32));
        }
        // these are older than any of those: in the air, called home, or (not old at all) only
        // just dropped
        for (i, dir) in crate::sphere::fib_sphere(spoken_for).enumerate() {
            let mut p = gem(dir, if i % 3 == 2 { 0.0 } else { 9000.0 });
            p.flying = i % 3 == 0;
            let mut e = w.spawn(p);
            if i % 3 == 1 {
                e.insert(HorizonBound(0));
            }
        }
        w
    };
    // how many there are, how many of those were spoken for, what they are worth together, and
    // where the big one lies
    let count = |w: &mut World| {
        let mut q = w.query::<(&Pickup, Has<HorizonBound>)>();
        let mut n = (0, 0, 0.0f32, Vec3::ZERO);
        for (p, called) in q.iter(w) {
            let PickupKind::Xp(v) = p.kind else { continue };
            n.0 += 1;
            n.1 += usize::from(v == 1.0 && (p.flying || called || p.popping()));
            n.2 += v;
            if v > 1.0 {
                n.3 = p.dir;
            }
        }
        n
    };
    let mut w = field(GEM_CAP - 100, 180);
    let oldest = crate::sphere::fib_sphere(GEM_CAP - 100).last().unwrap_or(Vec3::Y);
    w.run_system_once(gem_merge).map_err(|e| e.to_string())?;
    let (gems, spoken, xp, big) = count(&mut w);
    // (it hops a step to the side, as everything does that is dropped)
    let off = crate::sphere::arc_dist(big, oldest, w.resource::<CurrentPlanet>().radius);
    if spoken != 180 || gems > GEM_CAP || (xp - (GEM_CAP + 80) as f32).abs() > 0.5 || off > 1.4 {
        return Err(format!("a field of {} gems became {gems} worth {xp}, {spoken} of 180 left alone, the big one {off:.1} m from the oldest", GEM_CAP + 80));
    }
    let mut w = field(1, GEM_CAP + 80);
    w.run_system_once(gem_merge).map_err(|e| e.to_string())?;
    if count(&mut w).0 != GEM_CAP + 81 {
        return Err("gems were merged that were all on their way to somebody".into());
    }
    Ok(())
}
