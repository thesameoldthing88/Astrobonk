//! The horde: spawning director, great-circle steering with separation,
//! contact damage, special attackers (spitter / UFO / burrower), elites,
//! minibosses, stage bosses, and THE STATIC.

use crate::config::*;
use crate::content::enemies::{AffixSet, BossKind, EliteMods, EnemyKind};
use crate::content::palettes::Palette;
use crate::events_world::InStorm;
use crate::fx::{self, Pcolor, ParticleAssets, Shake};
use crate::horde::{self, Body, HordeMat, Taste};
use crate::messages::*;
use crate::planet::{random_dir, CurrentPlanet, StageScoped};
use crate::player::Player;
use crate::run::scaling::{self, Scaling};
use crate::run::RunState;
use crate::sphere;
use bevy::prelude::*;
use rand::Rng;
use std::collections::HashMap;

#[derive(Component)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub dir: Vec3,
    pub hover: f32,
    pub speed: f32,
    pub damage: f32,
    pub xp: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub elite: bool,
    pub contact_cd: f32,
    pub slow: f32,
    pub knock: Vec3,
    pub flash: f32,
    pub scale: f32,
    pub wobble: f32,
    /// Gait phase, advanced by DISTANCE travelled so the waddle matches real movement
    /// (code-art-animation skill, crowd tier — whole-transform animation only).
    pub stride: f32,
}

/// Reeling from a Sonic Whoopee / BROWN NOTE shove (`combat::apply_hits`): a stunned foe
/// neither advances nor attacks — every attacker query filters it out — though it still
/// slides with its knockback. HOST-only (a joiner sees its proxy stop). Bosses are immune.
#[derive(Component)]
pub struct Stunned {
    pub secs: f32,
}

/// HOST: stuns wear off.
pub fn tick_stuns(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut Stunned)>) {
    let dt = time.delta_secs();
    for (e, mut s) in &mut q {
        s.secs -= dt;
        if s.secs <= 0.0 {
            commands.entity(e).remove::<Stunned>();
        }
    }
}

#[derive(Component)]
pub struct Boss {
    pub kind: BossKind,
    pub attack_timer: f32,
    pub burst_timer: f32,
    pub phase: u8, // 0 = P1 (>66% HP), 1 = P2 (33-66%), 2 = P3 (<33%)
}

/// Which stage mark a miniboss was summoned for (0 = the 7:00 spike, 1 = the 2:00 one).
/// Host-only: it decides the guaranteed chest (§3), which reaches clients via RunSnapMsg.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MinibossSlot(pub u8);

/// The Craterpillar's head records the ground it has crossed so its body can
/// follow — a worm that literally laps the tiny planet.
#[derive(Component)]
pub struct CraterpillarHead {
    pub trail: std::collections::VecDeque<Vec3>, // recent head directions, front = newest
}

/// One body chunk following the head's trail at a fixed stride behind it.
#[derive(Component)]
pub struct CraterpillarSegment {
    pub head: Entity,
    pub idx: usize,
    pub damage: f32,
    pub scale: f32,
}

pub const WORM_SEGMENTS: usize = 12;
const WORM_STRIDE: usize = 2; // trail points between segments
const WORM_TRAIL_STEP: f32 = 0.55; // meters between recorded trail points

/// Judge Anubot's signature: a rotating "Verdict Beam" lighthouse sweep.
#[derive(Component)]
pub struct AnubotBeam {
    pub angle: f32,   // current sweep angle around the boss's up-axis
    pub state: u8,    // 0 idle, 1 charging (telegraph), 2 firing
    pub timer: f32,   // time left in the current state
}

impl Default for AnubotBeam {
    fn default() -> Self {
        Self { angle: 0.0, state: 0, timer: 2.5 }
    }
}

impl AnubotBeam {
    /// Sweep speed in rad/s: slow while charging (the telegraph), fast while firing, and
    /// faster each phase. Shared with the co-op client, which spins its copy of the beam
    /// between boss snapshots with exactly these numbers.
    pub fn spin(state: u8, phase: u8) -> f32 {
        let ph = phase as f32;
        match state {
            1 => 0.5,
            2 => 1.15 * (1.0 + 0.3 * ph),
            _ => 0.25,
        }
    }
    /// How long a state lasts once entered. The client restarts its local timer from this
    /// when a snapshot reports a new state, which is all the charge-up pose needs.
    pub fn state_secs(state: u8, phase: u8) -> f32 {
        let ph = phase as f32;
        match state {
            1 => 1.3 - 0.3 * ph,          // shorter telegraph as he enrages
            2 => 3.0 + 0.6 * ph,          // longer sweep
            _ => (2.6 - 0.7 * ph).max(0.8), // shorter rest
        }
    }
    /// World-space heading of the beam for a boss standing at `up`.
    pub fn heading(&self, up: Vec3) -> Vec3 {
        let base = sphere::tangent_frame(up).0;
        (Quat::from_axis_angle(up, self.angle) * base).normalize_or_zero()
    }
    /// What the body behind it turns to, standing at `from`: whoever it is after, or down its
    /// own light while that is lit (the light comes out of its eye).
    pub fn faces(&self, up: Vec3, from: Vec3, quarry: Vec3) -> Vec3 {
        if self.state == 0 { quarry } else { from + self.heading(up) * BEAM_LENGTH }
    }
}

#[derive(Component)]
pub struct AnubotBeamVis {
    pub boss: Entity,
    /// Its outline, for high contrast (bent to the world like the light itself).
    hull: Handle<Mesh>,
}

const BEAM_LENGTH: f32 = 34.0;
const BEAM_WIDTH: f32 = 2.4;

#[derive(Component)]
pub struct Spitter {
    pub cd: f32,
}

/// Long-range sniper: tracks the player with an aim line, then fires a railbolt.
#[derive(Component)]
pub struct Beamer {
    pub cd: f32,
    pub charging: f32, // >0 while painting the aim line
    pub aim: Vec3,     // locked tangent heading near the end of the charge
    /// Who this beamer committed to when the charge began. LATCHED on purpose: re-picking
    /// the nearest astronaut every frame during a 1.1s telegraph would make the aim line
    /// snap between players mid-sweep, turning the dodge tell into a lie.
    pub target: Option<Entity>,
}

/// The visible aim line while a Beamer charges: a row of dashes that MARCH toward the
/// target while the beamer tracks, then freeze and thicken once it locks (§13: the tell
/// reads by motion and shape, never by color alone).
#[derive(Component)]
pub struct AimLine {
    pub owner: Entity,
    /// Dash phase, 0..1 of one dash period. Stored (not derived from the clock) so a lock
    /// can freeze the pattern where it stands instead of snapping it.
    pub march: f32,
}

/// A Burrower's approach: a crack decal spreading across the ground over the spot it will
/// erupt from — the §13 "Burrower = cracking decal" tell. Host-spawned with the burrower,
/// streamed to joiners on the hazard lane, integrated by `crack_decals` everywhere.
#[derive(Component)]
pub struct CrackDecal {
    pub dir: Vec3,
    pub timer: f32,
    pub max: f32,
}

/// Presentation-only children that make a hazard readable without color: the sweep that
/// fills a telegraph toward impact, the inner safe ring of a slam, and the white outline
/// hull of high-contrast mode. Built by `decorate_hazards`; never simulated.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum HazardDecor {
    /// Grows from the center (disc) or the safe edge (ring) to the lethal edge at impact.
    Sweep,
    /// A slam's inner edge: inside it is safe.
    SafeRing,
    /// White inverted hull (high-contrast "danger = white outline").
    Outline,
}

/// Artillery: mortars the player's position with an AoE telegraph.
#[derive(Component)]
pub struct Lobber {
    pub cd: f32,
}

/// A mortar shell arcing between two surface points (visual; damage is the telegraph's).
#[derive(Component)]
pub struct MortarShell {
    pub from: Vec3,
    pub to: Vec3,
    pub t: f32,
    pub dur: f32,
}

#[derive(Component)]
pub struct Buried {
    pub timer: f32,
}

#[derive(Component)]
pub struct EnemyProjectile {
    pub dir: Vec3,
    pub heading: Vec3,
    pub speed: f32,
    pub damage: f32,
    pub life: f32,
    pub hover: f32,
}

/// Telegraph for boss slams / burrower emergence / mortar impacts.
/// `ring: true` hurts only near the edge band (dodge inward or out);
/// `ring: false` hurts the whole disc (get out entirely).
#[derive(Component)]
pub struct Telegraph {
    pub timer: f32,
    pub max: f32,
    pub radius: f32,
    pub damage: f32,
    pub dir: Vec3,
    pub ring: bool,
}

#[derive(Resource)]
pub struct EnemyAssets {
    /// Who they are (`horde.rs`): a mesh a kind, and the ONE material every body on the planet
    /// wears — each kind maps to the same handle, so a kind is one draw however many of it are
    /// flashing, burning or elite.
    pub meshes: HashMap<EnemyKind, Handle<Mesh>>,
    /// The same bodies for when they are far away (`horde::detail`).
    pub coarse_meshes: HashMap<EnemyKind, Handle<Mesh>>,
    pub mats: HashMap<EnemyKind, Handle<HordeMat>>,
    pub boss_meshes: HashMap<BossKind, Handle<Mesh>>,
    /// The Craterpillar's segments, by index: a different helmet each.
    pub bead_meshes: Vec<Handle<Mesh>>,
    /// The same material again, for whoever is not a kind (bosses and beads).
    pub horde_mat: Handle<HordeMat>,
    /// §4 "The Static is near-invisible at night": a ghost of The Static standing in the
    /// night wears this faint copy of its material (`daynight::night_static`).
    pub ghost_night_mat: Handle<HordeMat>,
    /// The light an elite wears round its edge (`horde::EdgeLight`).
    pub edge_mat: Handle<HordeMat>,
    pub beam_charge_mat: Handle<StandardMaterial>,
    pub beam_fire_mat: Handle<StandardMaterial>,
    pub proj_mesh: Handle<Mesh>,
    pub proj_mat: Handle<StandardMaterial>,
    pub ring_mesh: Handle<Mesh>,
    pub ring_mat: Handle<StandardMaterial>,
    /// See-through fill for the sweep disc inside a telegraph ring.
    pub ring_fill_mat: Handle<StandardMaterial>,
    pub disc_mesh: Handle<Mesh>,
    /// A Beamer's dashed aim line (and its outline hull).
    pub aim_mesh: Handle<Mesh>,
    pub aim_outline_mesh: Handle<Mesh>,
    /// The Burrower's crack decal (and its outline hull).
    pub crack_mesh: Handle<Mesh>,
    pub crack_outline_mesh: Handle<Mesh>,
    /// Outline hulls for the telegraph ring and enemy shots.
    pub ring_outline_mesh: Handle<Mesh>,
    pub proj_outline_mesh: Handle<Mesh>,
    /// Flat white, front faces culled: drawn slightly larger than a hazard, only its far
    /// side shows — a white rim around the shape (the inverted-hull outline).
    pub outline_mat: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub struct SpatialHash {
    pub map: HashMap<IVec3, Vec<(Entity, Vec3)>>,
    /// The shell the members live in: the least and greatest distance from the planet's
    /// centre over every member at the last rebuild. The horde is a skin a few metres thick
    /// on a sphere, so most cells of a query's cube hold nothing and need no probe.
    pub shell: (f32, f32),
}

impl Default for SpatialHash {
    fn default() -> Self {
        Self { map: HashMap::new(), shell: (f32::INFINITY, f32::NEG_INFINITY) }
    }
}

/// Distance from `p` to the cell span `[k·cell, (k+1)·cell)` along one axis (0 inside it).
fn axis_gap(p: f32, k: i32) -> f32 {
    let lo = k as f32 * ENEMY_SEPARATION_CELL;
    (lo - p).max(p - (lo + ENEMY_SEPARATION_CELL)).max(0.0)
}

impl SpatialHash {
    pub fn key(pos: Vec3) -> IVec3 {
        (pos / ENEMY_SEPARATION_CELL).floor().as_ivec3()
    }

    /// Every member that could lie within `radius` of `pos` (cell-based: a superset, never
    /// missing one). Probes only the cells that both touch the query ball and cross the
    /// members' shell (M18: the old full-cube scan was 3,375 probes for a homing seeker's
    /// 14 m and 9,261 for the comet's 22 m; `spatial_hash_self_check` reports the new ones).
    pub fn near<'a>(&'a self, pos: Vec3, radius: f32) -> impl Iterator<Item = (Entity, Vec3)> + 'a {
        self.cells(pos, radius).flat_map(move |k| self.map.get(&k).into_iter().flatten().copied())
    }

    /// The cells a `near` query probes.
    fn cells(&self, pos: Vec3, radius: f32) -> impl Iterator<Item = IVec3> {
        let cell = ENEMY_SEPARATION_CELL;
        let r = (radius / cell).ceil() as i32;
        let c = Self::key(pos);
        let (lo, hi) = self.shell;
        (-r..=r)
            .flat_map(move |x| (-r..=r).map(move |y| (c.x + x, c.y + y)))
            .flat_map(move |(kx, ky)| {
                // the z cells of this column the ball reaches (none if it misses the column)
                let (gx, gy) = (axis_gap(pos.x, kx), axis_gap(pos.y, ky));
                let rest = radius * radius - gx * gx - gy * gy;
                let (z0, z1) = if rest < 0.0 {
                    (1, 0)
                } else {
                    let s = rest.sqrt();
                    (((pos.z - s) / cell).floor() as i32, ((pos.z + s) / cell).floor() as i32)
                };
                (z0..=z1).map(move |kz| IVec3::new(kx, ky, kz))
            })
            .filter(move |k| {
                // the cell's nearest and farthest points from the planet's centre
                let min = k.as_vec3() * cell;
                let max = min + Vec3::splat(cell);
                let near = Vec3::ZERO.clamp(min, max).length();
                let far = min.abs().max(max.abs()).length();
                far >= lo && near <= hi
            })
    }
}

/// Headless self-check (M18): `SpatialHash::near` finds exactly what a brute-force scan
/// finds within the radius, on a crowd scattered over a planet's skin, for the radii the
/// game queries — and says how much of the old cube scan it skips.
pub fn spatial_hash_self_check() -> Result<String, String> {
    use rand::SeedableRng;
    let mut rng = rand::rngs::StdRng::seed_from_u64(0x5A7);
    let radius_planet = 140.0;
    let mut hash = SpatialHash::default();
    let mut all: Vec<(Entity, Vec3)> = Vec::new();
    for i in 0..1200u32 {
        let dir = random_dir(&mut rng);
        let pos = dir * (radius_planet + rng.gen_range(-3.0..4.5));
        all.push((Entity::from_raw_u32(i + 1).unwrap(), pos));
    }
    // cluster a third of them around one spot, like a horde on the player
    let hot = Vec3::Y * radius_planet;
    for (_, p) in all.iter_mut().take(400) {
        let jitter = Vec3::new(rng.gen_range(-18.0..18.0), 0.0, rng.gen_range(-18.0..18.0));
        *p = (hot + jitter).normalize() * (radius_planet + rng.gen_range(-1.0..3.0));
    }
    hash.fill(all.iter().copied());
    let mut report = Vec::new();
    for (q, radius) in [(hot, 14.0), (hot, 22.0), (hot + Vec3::X * 7.0, 2.2), (hot, 0.8), (Vec3::X * 141.0, 22.0)] {
        let mut got: Vec<Entity> = hash.near(q, radius).filter(|(_, p)| p.distance(q) <= radius).map(|(e, _)| e).collect();
        let mut want: Vec<Entity> = all.iter().filter(|(_, p)| p.distance(q) <= radius).map(|(e, _)| *e).collect();
        got.sort();
        want.sort();
        if got != want {
            return Err(format!("near({radius} m) found {} of the {} within reach", got.len(), want.len()));
        }
        let cube = (2 * (radius / ENEMY_SEPARATION_CELL).ceil() as usize + 1).pow(3);
        report.push(format!("{radius}m {}/{cube}", hash.cells(q, radius).count()));
    }
    Ok(report.join(", "))
}

#[derive(Resource)]
pub struct Director {
    pub spawn_bank: f32,
    /// Seconds to the next elite roll (`ELITE_ROLL_SECS` cadence).
    pub elite_timer: f32,
    /// Seconds since the last elite — the pity guarantee's clock.
    pub since_elite: f32,
    /// A roll succeeded: the next crowd spawn comes out elite.
    pub elite_pending: bool,
    /// Seconds of post-kill "exhale" left (§3 run arc).
    pub exhale: f32,
    /// Bosses alive last tick; a drop means one just fell and the horde exhales.
    pub bosses_alive: usize,
    pub tick: f32,
    /// The overflow valve (GDD §9 "overflow merges into The Static"): spawns the live cap
    /// had no room for, banked this stage instead of discarded. They come back as extra
    /// ghosts once The Static rises (`STATIC_BACKLOG_DRAIN` a second, when there is room).
    pub static_backlog: f32,
    /// Far stragglers the valve has handed to The Static this stage (see `director_spawn`).
    pub static_recycled: u32,
    /// The "THE STATIC IS GATHERING" line has been shown this stage.
    pub gathering_told: bool,
}

impl Default for Director {
    fn default() -> Self {
        Self {
            spawn_bank: 0.0,
            elite_timer: ELITE_ROLL_SECS,
            since_elite: 0.0,
            elite_pending: false,
            exhale: 0.0,
            bosses_alive: 0,
            tick: 0.0,
            static_backlog: 0.0,
            static_recycled: 0,
            gathering_told: false,
        }
    }
}

/// A Beamer's aim line: AIM_DASHES dashes along local -Z (the `frame_quat` forward) over one
/// unit of length, unit cross-section — the transform stretches it to the line's length and
/// thickness, and slides it forward by the march phase. `pad` fattens every dash for the
/// outline hull.
fn aim_dash_mesh(pad: f32) -> Mesh {
    let mut m = crate::meshkit::MeshData::new();
    let period = 1.0 / AIM_DASHES as f32;
    let dash = period * 0.55;
    for i in 0..AIM_DASHES {
        let z = -(i as f32 * period + dash * 0.5);
        m.add_box(Vec3::new(1.0 + pad, 1.0 + pad, dash + pad * 0.02), crate::meshkit::at(Vec3::new(0.0, 0.0, z)), Color::WHITE);
    }
    m.build()
}

/// The Burrower's crack decal: seven jagged three-segment cracks radiating from a small
/// hub, flat in the local XZ plane (the ground once `frame_quat` stands it on the surface),
/// radius 1. Hand-laid rather than random so every machine draws the same crack.
fn crack_mesh(width: f32) -> Mesh {
    let mut m = crate::meshkit::MeshData::new();
    const CRACKS: [(f32, [f32; 3]); 7] = [
        (0.0, [0.25, -0.30, 0.20]),
        (0.95, [-0.20, 0.35, -0.10]),
        (1.75, [0.30, 0.10, -0.35]),
        (2.60, [-0.25, -0.20, 0.30]),
        (3.45, [0.15, 0.30, -0.25]),
        (4.40, [-0.30, 0.05, 0.25]),
        (5.35, [0.20, -0.25, -0.20]),
    ];
    for (base, bends) in CRACKS {
        let mut from = Vec2::ZERO;
        let mut ang = base;
        for (k, bend) in bends.iter().enumerate() {
            ang += bend;
            let len = [0.38, 0.34, 0.28][k];
            let to = from + Vec2::new(ang.cos(), ang.sin()) * len;
            let mid = (from + to) * 0.5;
            let w = width * (1.0 - 0.25 * k as f32); // cracks taper toward their tips
            m.add_box(
                Vec3::new(w, 0.02 + width * 0.2, len + w * 0.5),
                Transform::from_translation(Vec3::new(mid.x, 0.0, mid.y))
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - ang)),
                Color::WHITE,
            );
            from = to;
        }
    }
    m.add_cylinder(0.12 + width, 0.03 + width * 0.2, 7, crate::meshkit::at(Vec3::ZERO), Color::WHITE);
    m.build()
}

/// Danger material colors in a palette: ring, ring fill, shot, beam charge, beam fire. The
/// materials are unlit — they draw exactly this base color — and the Standard palette keeps
/// the exact canon look.
fn danger_looks(p: Palette) -> [Color; 5] {
    let d = p.danger();
    [d, d.with_alpha(0.2), p.danger_shot(), p.danger_charge(), p.beam_fire()]
}

pub fn setup_enemy_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut bodies: ResMut<Assets<HordeMat>>,
) {
    let horde_mat = bodies.add(horde::material());
    commands.insert_resource(EnemyAssets {
        meshes: EnemyKind::ALL.into_iter().map(|k| (k, meshes.add(Body::Crowd(k).mesh()))).collect(),
        coarse_meshes: EnemyKind::ALL.into_iter().map(|k| (k, meshes.add(Body::Crowd(k).coarse_mesh()))).collect(),
        mats: EnemyKind::ALL.into_iter().map(|k| (k, horde_mat.clone())).collect(),
        boss_meshes: Body::BOSSES.into_iter().map(|b| (b, meshes.add(Body::Boss(b).mesh()))).collect(),
        bead_meshes: (0..WORM_SEGMENTS).map(|i| meshes.add(Body::Bead(i).mesh())).collect(),
        horde_mat,
        ghost_night_mat: bodies.add(horde::night_material()),
        edge_mat: bodies.add(horde::edge_material()),
        beam_charge_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.7, 0.2, 0.35),
            emissive: LinearRgba::rgb(1.2, 0.7, 0.1),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        beam_fire_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.3, 0.15),
            emissive: LinearRgba::rgb(4.0, 0.8, 0.2),
            unlit: true,
            ..default()
        }),
        proj_mesh: meshes.add(barb()),
        proj_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.9, 0.3, 0.9),
            emissive: LinearRgba::rgb(2.4, 0.5, 2.4),
            unlit: true,
            ..default()
        }),
        ring_mesh: meshes.add(Mesh::from(Torus::new(0.9, 1.0))),
        // Telegraph looks are (re)applied from the palette by `apply_danger_palette`; these
        // are the canon values the Standard palette keeps. The depth bias keeps a flat ring
        // readable where it crosses a bump in the terrain instead of vanishing into it.
        ring_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.25, 0.1),
            emissive: LinearRgba::rgb(3.0, 0.5, 0.1),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            depth_bias: 40.0,
            ..default()
        }),
        ring_fill_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.25, 0.1, 0.2),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            depth_bias: 20.0,
            ..default()
        }),
        disc_mesh: meshes.add(Mesh::from(Cylinder::new(1.0, 0.004))),
        aim_mesh: meshes.add(aim_dash_mesh(0.0)),
        aim_outline_mesh: meshes.add(aim_dash_mesh(0.45)),
        crack_mesh: meshes.add(crack_mesh(0.07)),
        crack_outline_mesh: meshes.add(crack_mesh(0.11)),
        ring_outline_mesh: meshes.add(Mesh::from(Torus::new(0.88, 1.02))),
        proj_outline_mesh: meshes.add(Mesh::from(Sphere::new(0.38))),
        outline_mat: materials.add(StandardMaterial {
            base_color: Color::WHITE,
            unlit: true,
            cull_mode: Some(bevy::render::render_resource::Face::Front),
            depth_bias: 30.0,
            ..default()
        }),
    });
}

pub fn rebuild_hash(
    mut hash: ResMut<SpatialHash>,
    planet: Option<Res<CurrentPlanet>>,
    q: Query<(Entity, &Transform, &Enemy, Has<Buried>)>,
) {
    hash.fill(q.iter().filter_map(|(e, tf, en, buried)| {
        // A Trencher tunnelling under the crust is out of reach — its ridge is the tell,
        // not a target.
        if buried && en.kind == EnemyKind::Trencher {
            return None;
        }
        // Column-hitbox fliers are filed where the weapons fly: under their body.
        let at = match &planet {
            Some(p) if en.kind.column_hitbox() => p.surface_point(en.dir) + en.dir * COLUMN_HIT_HEIGHT,
            _ => tf.translation,
        };
        Some((e, at))
    }));
}

impl SpatialHash {
    /// Replace the contents (keeping the cells' allocations) and re-measure the shell.
    pub fn fill(&mut self, members: impl Iterator<Item = (Entity, Vec3)>) {
        for v in self.map.values_mut() {
            v.clear();
        }
        let mut shell = (f32::INFINITY, f32::NEG_INFINITY);
        for (e, pos) in members {
            let d = pos.length();
            shell = (shell.0.min(d), shell.1.max(d));
            self.map.entry(Self::key(pos)).or_default().push((e, pos));
        }
        self.map.retain(|_, v| !v.is_empty());
        self.shell = shell;
    }
}

/// One crowd enemy of any kind, sized by a run's `Scaling` — THE entry point for anything
/// that adds to the horde outside the director: boss phase adds (P13's Sandstorm Court
/// Aegis Drones and Final Judgment Beamer Primes), a sprung Mimic, the headless probes.
/// Everything a kind needs to behave (its `bestiary` components, a Burrower's crack) comes
/// with it. Returns the new enemy.
#[allow(clippy::too_many_arguments)]
pub fn spawn_enemy_at(
    commands: &mut Commands,
    assets: &EnemyAssets,
    planet: &CurrentPlanet,
    kind: EnemyKind,
    dir: Vec3,
    elite: bool,
    sc: &Scaling,
    rng: &mut impl Rng,
) -> Entity {
    let (hp, dmg) = if kind == EnemyKind::Ghost { (sc.hp * sc.static_hp, sc.dmg * sc.static_dmg) } else { (sc.hp, sc.dmg) };
    // §9: every elite of the horde is Glitched — 1-3 stacked affixes, more with t, d and Δ
    let affixes = if elite { crate::content::enemies::roll_affixes(kind, sc.affix_extra, sc.delta, rng) } else { AffixSet::EMPTY };
    spawn_enemy_affixed(commands, assets, planet, kind, dir, elite, hp, dmg, affixes, rng)
}

/// One crowd enemy with explicit HP/damage multipliers (see `spawn_enemy_at`). Public so the
/// headless probes can stage an exact scene (a comet tail). An elite spawned here is a
/// plain one — no affixes (`spawn_enemy_affixed` gives it some).
#[allow(clippy::too_many_arguments)]
pub fn spawn_enemy(
    commands: &mut Commands,
    assets: &EnemyAssets,
    planet: &CurrentPlanet,
    kind: EnemyKind,
    dir: Vec3,
    elite: bool,
    hp_mult: f32,
    dmg_mult: f32,
    rng: &mut impl Rng,
) -> Entity {
    spawn_enemy_affixed(commands, assets, planet, kind, dir, elite, hp_mult, dmg_mult, AffixSet::EMPTY, rng)
}

/// `spawn_enemy`, wearing `affixes` (§9 Glitched elites): their numbers (`affixes::stat_mods`)
/// and what each needs to act (`affixes::attach`). The light it wears for them is
/// `horde::aura_of`.
#[allow(clippy::too_many_arguments)]
pub fn spawn_enemy_affixed(
    commands: &mut Commands,
    assets: &EnemyAssets,
    planet: &CurrentPlanet,
    kind: EnemyKind,
    dir: Vec3,
    elite: bool,
    hp_mult: f32,
    dmg_mult: f32,
    affixes: AffixSet,
    rng: &mut impl Rng,
) -> Entity {
    let def = kind.def();
    let (affix_hp, affix_speed, affix_dmg) = crate::affixes::stat_mods(affixes);
    let scale = def.scale * if elite { EliteMods::SCALE } else { 1.0 } * rng.gen_range(0.92..1.1);
    let hp = def.hp * hp_mult * if elite { EliteMods::HP } else { 1.0 } * affix_hp;
    let pos = planet.surface_point(dir) + dir * (def.hover + scale * 0.6);
    let enemy = Enemy {
        kind,
        dir,
        hover: def.hover,
        speed: def.speed * rng.gen_range(0.9..1.15) * affix_speed,
        damage: def.damage * dmg_mult * if elite { EliteMods::DMG } else { 1.0 } * affix_dmg,
        xp: def.xp * if elite { EliteMods::XP } else { 1.0 },
        hp,
        max_hp: hp,
        elite,
        contact_cd: 0.0,
        slow: 0.0,
        knock: Vec3::ZERO,
        flash: 0.0,
        scale,
        wobble: rng.gen_range(0.0..6.28),
        stride: rng.gen_range(0.0..6.28),
    };
    let mut cmd = commands.spawn((
        horde::body(assets.meshes[&kind].clone(), assets.mats[&kind].clone()),
        Transform::from_translation(pos).with_scale(Vec3::splat(scale)),
        StageScoped,
    ));
    crate::affixes::attach(&mut cmd, affixes, dir, &enemy, rng);
    cmd.insert(enemy);
    if kind == EnemyKind::Spitter || kind == EnemyKind::Ufo {
        cmd.insert(Spitter { cd: rng.gen_range(1.0..3.0) });
    }
    if kind == EnemyKind::Burrower {
        cmd.insert(Buried { timer: BURROW_SECS });
    }
    if kind == EnemyKind::Beamer {
        cmd.insert(Beamer { cd: rng.gen_range(2.0..4.0), charging: 0.0, aim: Vec3::ZERO, target: None });
    }
    if kind == EnemyKind::Lobber {
        cmd.insert(Lobber { cd: rng.gen_range(2.5..5.0) });
    }
    // the §9 batch-1 kinds carry their behaviour (and the look a client streams)
    crate::bestiary::attach(&mut cmd, kind, dir, rng);
    let id = cmd.id();
    if kind == EnemyKind::Burrower {
        // the ground cracks over the burrow for exactly as long as it stays under
        spawn_crack_decal(commands, assets, planet, dir, BURROW_SECS);
    }
    id
}

/// Timer-driven wave spawner. Runs while playing.
///
/// Budget per second = `Rate_base` (the §3 arc beats) × the breathing modifier (hold while a
/// miniboss is up, exhale after a boss falls) × `Scaling::spawn` (run time, depth, Δ, party).
///
/// The live cap counts the CROWD only — pots are scenery and bosses arrive on the clock, so
/// neither takes a horde slot (L16). A budget the cap has no room for is not thrown away
/// (M16, GDD §9 "overflow merges into The Static"):
/// 1. crowd enemies stranded far from every astronaut — beyond `STATIC_RECYCLE_ARC`, over
///    any horizon, adding nothing but a filled slot — dissolve into The Static, farthest
///    first, and the same budget spawns fresh over the players' horizon: the pressure stays
///    where the fighting is instead of piling up behind a kite;
/// 2. whatever still does not fit is banked in `Director::static_backlog` and pours out as
///    extra ghosts once The Static rises — the ones the planet could not hold are waiting.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn director_spawn(
    mut commands: Commands,
    time: Res<Time>,
    mut director: ResMut<Director>,
    mut game_rng: ResMut<crate::run::GameRng>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    q_player: Query<(&Player, &crate::run::PlayerState)>,
    q_crowd: Query<(Entity, &Enemy, Has<Buried>), (Without<crate::interact::Pot>, Without<Boss>)>,
    q_boss: Query<&Boss>,
    (crawl, mut gimmicks): (Res<crate::gimmicks::Crawl>, ResMut<crate::gimmicks::GimmickTelemetry>),
    mut banners: MessageWriter<BannerMsg>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // Anchors to spawn around — one per living astronaut, round-robined below so each
    // player gets their own share of the horde arriving over THEIR horizon. A Signal Flare
    // carrier (§7: "enemies always know where you are") is listed twice — a double share —
    // and theirs lands closer (the flag).
    let mut anchors: Vec<(Vec3, bool)> = Vec::new();
    // Standing astronauts only: a Tumbling Beacon (or a body The Static claimed) is no
    // longer where the horde arrives, and doesn't keep it at full party size (L17).
    for (p, ps) in q_player.iter().filter(|(_, ps)| !ps.dead) {
        anchors.push((p.dir, ps.revealed()));
        if ps.revealed() {
            anchors.push((p.dir, true));
        }
    }
    if anchors.is_empty() {
        return;
    }
    let party = scaling::living_party(q_player.iter().map(|(_, ps)| ps));
    let rng = &mut game_rng.0; // deterministic spawn stream from the run seed

    let alive = q_crowd.iter().count();
    // Party scaling (GDD §11) lives in the Scaling too: more players means more horde, but
    // sub-linearly — a full budget per player doubles density and blows the cap, while no
    // bump at all gives each player half a horde.
    let sc = Scaling::for_run(&run, party);
    // §4: a wave aimed at an astronaut standing in the night lands closer
    let sun = crate::daynight::Sun::of(&run);

    // Breathing: a boss count that dropped since last tick means one just fell.
    let bosses_now = q_boss.iter().count();
    if bosses_now < director.bosses_alive {
        director.exhale = SPAWN_EXHALE_SECS;
    }
    director.bosses_alive = bosses_now;
    director.exhale = (director.exhale - dt).max(0.0);
    let miniboss_alive = q_boss.iter().any(|b| !b.kind.def().is_stage_boss);

    let rate = scaling::spawn_rate_base(run.timer, run.static_active, run.static_timer)
        * if run.static_active { sc.static_rate } else { scaling::beat_modifier(miniboss_alive, director.exhale) }
        * sc.spawn;
    director.spawn_bank += rate * dt;
    director.tick += dt;
    // The backlog rejoins through The Static's own door.
    if run.static_active && director.static_backlog > 0.0 {
        let drain = (STATIC_BACKLOG_DRAIN * dt).min(director.static_backlog);
        director.static_backlog -= drain;
        director.spawn_bank += drain;
    }

    // Elite rolls (see config::ELITE_ROLL_SECS). The Static has no elites.
    if !run.static_active {
        director.elite_timer -= dt;
        director.since_elite += dt;
        if director.elite_timer <= 0.0 {
            director.elite_timer += ELITE_ROLL_SECS;
            // §8 Farside: elites prowl the Moon's far hemisphere (+20% with the party there)
            let far = crate::daynight::farside_elite_mult(planet.kind, anchors.iter().map(|(d, _)| *d));
            if rng.gen_bool((sc.elite_chance * far).min(1.0) as f64) {
                director.elite_pending = true;
            }
        }
        // the pity guarantee waits out the cold open ("I have room")
        let cold_open = run.timer > SPAWN_RATE_BEATS[1].0;
        if director.since_elite >= ELITE_PITY_SECS && !cold_open {
            director.elite_pending = true;
        }
    }

    if director.tick < 0.25 {
        return;
    }
    director.tick = 0.0;

    let budget = director.spawn_bank.floor() as usize;
    if budget == 0 {
        return;
    }
    director.spawn_bank -= budget as f32;

    let cap = sc.live_cap;
    let mut room = cap.saturating_sub(alive);
    if budget > room {
        // 1. The far stragglers go first (never an elite — its loot is promised — nor a
        // Burrower mid-ambush). Arc to the NEAREST astronaut, so a co-op squad split
        // across the planet keeps both hordes.
        let want = budget - room;
        let mut far: Vec<(f32, Entity)> = q_crowd
            .iter()
            .filter(|(_, e, buried)| !e.elite && !*buried)
            .filter_map(|(ent, e, _)| {
                let arc = anchors
                    .iter()
                    .map(|(a, _)| sphere::arc_dist(e.dir, *a, planet.radius))
                    .fold(f32::INFINITY, f32::min);
                (arc > STATIC_RECYCLE_ARC).then_some((arc, ent))
            })
            .collect();
        if far.len() > want {
            far.select_nth_unstable_by(want - 1, |a, b| b.0.total_cmp(&a.0));
            far.truncate(want);
        }
        for (_, ent) in &far {
            commands.entity(*ent).despawn();
        }
        director.static_recycled += far.len() as u32;
        room += far.len();
        // 2. The rest waits in The Static.
        let overflow = budget.saturating_sub(room);
        director.static_backlog = (director.static_backlog + overflow as f32).min(STATIC_BACKLOG_MAX);
        if !run.static_active && !director.gathering_told && director.static_backlog >= STATIC_GATHERING_TELL {
            director.gathering_told = true;
            banners.write(BannerMsg("THE STATIC IS GATHERING. IT KEEPS WHAT THE PLANET CAN'T HOLD.".into()));
        }
    }
    let n = budget.min(room);
    // Live horde by kind, for the world's per-kind caps (pots and boss heads are not horde).
    let mut by_kind = vec![0u32; EnemyKind::ALL.len()];
    if n > 0 {
        for (_, e, _) in &q_crowd {
            by_kind[e.kind.index()] += 1;
        }
    }
    let table = crate::content::enemies::spawn_table(planet.kind);
    for i in 0..n {
        let (anchor, flare) = anchors[i % anchors.len()];
        let heading = {
            let (t, b) = sphere::tangent_frame(anchor);
            let a = rng.gen_range(0.0..std::f32::consts::TAU);
            t * a.cos() + b * a.sin()
        };
        // one draw either way: the band changes, the stream does not
        let band = if flare {
            SIGNAL_FLARE_SPAWN_ARC_MIN..SIGNAL_FLARE_SPAWN_ARC_MAX
        } else {
            SPAWN_ARC_MIN..SPAWN_ARC_MAX
        };
        let night = sun.spawn_arc(anchor);
        let arc = rng.gen_range(band) * night;
        let dir = sphere::offset_dir(anchor, heading, arc, planet.radius);

        if run.static_active {
            // the Dark Moon's CRAWL: The Static erupts where it was seen massing
            let dir = match crawl.ghost_dir(rng, planet.radius) {
                Some(d) => {
                    gimmicks.crawl_ghosts += 1;
                    d
                }
                None => dir,
            };
            spawn_enemy_at(&mut commands, &assets, &planet, EnemyKind::Ghost, dir, false, &sc, rng);
            continue;
        }

        // The world's table picks the kind (on the chain-wide mix clock, so later stages keep
        // their later mix — M17); P01's scaling already decided how many and how tough. A
        // pending elite waits for a kind that may carry it.
        let Some(row) = crate::content::enemies::pick_spawn(table, scaling::mix_secs(run.timer, run.stage), &by_kind, sc.party_spawn, rng) else {
            continue;
        };
        let kind = row.kind;
        by_kind[kind.index()] += 1;
        let elite = row.can_elite && std::mem::take(&mut director.elite_pending);
        if elite {
            director.since_elite = 0.0;
        }
        // Burrowers ambush: spawn close.
        let dir = if kind == EnemyKind::Burrower {
            let arc = rng.gen_range(9.0..16.0) * night;
            sphere::offset_dir(anchor, heading, arc, planet.radius)
        } else {
            dir
        };
        spawn_enemy_at(&mut commands, &assets, &planet, kind, dir, elite, &sc, rng);
    }
}

/// Spawn a boss or miniboss 30 m from `player_dir`; returns the head entity.
pub fn spawn_boss(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &EnemyAssets,
    planet: &CurrentPlanet,
    player_dir: Vec3,
    kind: BossKind,
    sc: &Scaling,
) -> Entity {
    let def = kind.def();
    let mut rng = rand::thread_rng();
    let heading = {
        let (t, b) = sphere::tangent_frame(player_dir);
        let a = rng.gen_range(0.0..std::f32::consts::TAU);
        t * a.cos() + b * a.sin()
    };
    let dir = sphere::offset_dir(player_dir, heading, 30.0, planet.radius);
    let hp = def.hp * sc.boss_hp;
    let pos = planet.surface_point(dir) + dir * def.scale * 0.8;
    let is_worm = kind == BossKind::Craterpillar;
    let is_anubot = kind == BossKind::Anubot;
    let contact_dmg = def.damage * sc.boss_dmg;
    let head = commands
        .spawn((
            Enemy {
                kind: EnemyKind::Bruiser,
                dir,
                hover: 0.0,
                speed: def.speed,
                damage: contact_dmg,
                xp: 50.0,
                hp,
                max_hp: hp,
                elite: true,
                contact_cd: 0.0,
                slow: 0.0,
                knock: Vec3::ZERO,
                flash: 0.0,
                scale: def.scale,
                wobble: 0.0,
                stride: 0.0,
            },
            Boss { kind, attack_timer: 4.0, burst_timer: 7.0, phase: 0 },
            horde::body(assets.boss_meshes[&kind].clone(), assets.horde_mat.clone()),
            Transform::from_translation(pos).with_scale(Vec3::splat(def.scale)),
            StageScoped,
        ))
        .id();

    if is_worm {
        commands
            .entity(head)
            .insert(CraterpillarHead { trail: std::collections::VecDeque::new() });
        // Body chunks trail behind, tapering toward the tail.
        for i in 0..WORM_SEGMENTS {
            let seg_scale = def.scale * (0.85 - 0.03 * i as f32).max(0.4);
            commands.spawn((
                CraterpillarSegment { head, idx: i, damage: contact_dmg * 0.7, scale: seg_scale },
                horde::body(assets.bead_meshes[i].clone(), assets.horde_mat.clone()),
                Transform::from_translation(pos).with_scale(Vec3::splat(seg_scale)),
                StageScoped,
            ));
        }
    }

    if is_anubot {
        commands.entity(head).insert(AnubotBeam::default());
        spawn_anubot_beam_vis(commands, meshes, assets, planet, head);
    }
    head
}

/// Bosses escalate as their HP drops: at 66% and 33% they ENRAGE (faster, hit harder,
/// attack more often) and erupt a ring of adds around the player — the Craterpillar's
/// "burrow bloom" and Anubot's "sandstorm court". Reads as the fight changing shape.
#[allow(clippy::too_many_arguments)]
pub fn boss_phase_system(
    mut commands: Commands,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    mut shake: ResMut<Shake>,
    q_player: Query<(Entity, &Player, &crate::run::PlayerState)>,
    mut q_boss: Query<(&mut Enemy, &mut Boss)>,
    q_live: Query<(), With<Enemy>>,
    q_horde: Query<&Enemy, (Without<Boss>, Without<crate::interact::Pot>)>,
    mut banners: MessageWriter<BannerMsg>,
    mut sfx: MessageWriter<SfxMsg>,
) {
    let snaps: Vec<crate::player::AstronautSnap> = q_player
        .iter()
        .filter(|(_, _, ps)| !ps.dead)
        .map(|(e, p, _)| crate::player::AstronautSnap { entity: e, dir: p.dir, pos: Vec3::ZERO })
        .collect();
    let mut rng = rand::thread_rng();
    let sc = Scaling::for_run(&run, scaling::living_party(q_player.iter().map(|(_, _, ps)| ps)));
    // the phase rings respect the live cap like every other spawn (L20)
    let mut room = sc.live_cap.saturating_sub(q_live.iter().count());

    for (mut enemy, mut boss) in &mut q_boss {
        if enemy.hp <= 0.0 || enemy.max_hp <= 0.0 {
            continue;
        }
        let frac = enemy.hp / enemy.max_hp;
        let want = if frac < 0.33 { 2 } else if frac < 0.66 { 1 } else { 0 };
        if want <= boss.phase {
            continue;
        }
        boss.phase = want;

        // enrage
        enemy.speed *= 1.28;
        enemy.damage *= 1.22;
        boss.attack_timer = boss.attack_timer.min(1.5);
        boss.burst_timer = boss.burst_timer.min(2.0);

        // announce + juice
        let name = boss.kind.def().name;
        let label = match want {
            1 => match boss.kind {
                BossKind::Craterpillar => "BURROW BLOOM",
                BossKind::Anubot => "SANDSTORM COURT",
                _ => "ENRAGED",
            },
            _ => match boss.kind {
                BossKind::Craterpillar => "HELMET CHOIR",
                BossKind::Anubot => "FINAL JUDGMENT",
                _ => "ENRAGED",
            },
        };
        banners.write(BannerMsg(format!("{name} — {label}!")));
        sfx.write(SfxMsg(Sfx::BossRoar));
        shake.add(SHAKE_ENEMY_SLAM_MAX);

        // encirclement burst: a ring of adds crests the horizon around the player
        let ring = (8 + want as usize * 3).min(room);
        room -= ring;
        // Encircle whoever this boss is closest to; if nobody is up, skip the ring but
        // keep the enrage above — phases must not depend on finding a player.
        let Some(victim) = crate::player::nearest_astronaut(enemy.dir, &snaps, planet.radius) else {
            continue;
        };
        let (t, b) = sphere::tangent_frame(victim.dir);
        // the ring is drawn from the world's table (its per-kind caps included), at least as
        // late in the stage as a mid-fight mix
        let table = crate::content::enemies::spawn_table(planet.kind);
        let mut by_kind = vec![0u32; EnemyKind::ALL.len()];
        for e in &q_horde {
            by_kind[e.kind.index()] += 1;
        }
        for i in 0..ring {
            let a = i as f32 / ring as f32 * std::f32::consts::TAU + rng.gen_range(-0.2..0.2);
            let heading = t * a.cos() + b * a.sin();
            let arc = rng.gen_range(SPAWN_ARC_MIN..SPAWN_ARC_MAX);
            let dir = sphere::offset_dir(victim.dir, heading, arc, planet.radius);
            let Some(row) = crate::content::enemies::pick_spawn(table, scaling::mix_secs(run.timer, run.stage).max(300.0), &by_kind, sc.party_spawn, &mut rng) else {
                continue;
            };
            by_kind[row.kind.index()] += 1;
            let elite = want == 2 && row.can_elite && rng.gen_bool(0.25);
            spawn_enemy_at(&mut commands, &assets, &planet, row.kind, dir, elite, &sc, &mut rng);
        }
    }
}

/// Judge Anubot's Verdict Beam — a lighthouse railbeam that telegraphs, then sweeps the
/// surface. Idle → charge (dim, slow rotate) → fire (bright, faster, damaging) → idle.
/// HOST-only: this advances the beam and deals the damage. What it looks like is
/// `anubot_beam_visuals`, which a co-op client runs on its streamed copy of the boss.
pub fn anubot_beam_system(
    time: Res<Time>,
    q_player: Query<(Entity, &Transform), (With<Player>, Without<AnubotBeam>)>,
    mut q_boss: Query<(Entity, &Transform, &Enemy, &Boss, &mut AnubotBeam), Without<Stunned>>,
    mut writer: MessageWriter<PlayerHitMsg>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // Every astronaut in the corridor is hit — a sweeping beam is AoE, not single-target.
    let ppos: Vec<(Entity, Vec3)> = q_player.iter().map(|(e, t)| (e, t.translation)).collect();
    for (e, tf, enemy, boss, mut beam) in &mut q_boss {
        beam.timer -= dt;
        beam.angle = (beam.angle + AnubotBeam::spin(beam.state, boss.phase) * dt) % std::f32::consts::TAU;
        if beam.timer <= 0.0 {
            beam.state = match beam.state {
                0 => 1,
                1 => 2,
                _ => 0,
            };
            beam.timer = AnubotBeam::state_secs(beam.state, boss.phase);
        }
        // damage while firing
        if beam.state != 2 {
            continue;
        }
        let up = tf.translation.normalize_or_zero();
        let heading = beam.heading(up);
        for (pe, pp) in ppos.iter().copied() {
            let v = pp - tf.translation;
            let along = v.dot(heading);
            let perp = (v - heading * along - up * v.dot(up)).length();
            if along > 0.0 && along < BEAM_LENGTH && perp < BEAM_WIDTH {
                writer.write(PlayerHitMsg {
                    victim: pe,
                    amount: enemy.damage * 1.2,
                    from: tf.translation,
                    attacker: Some(e),
                });
            }
        }
    }
}

/// The Verdict Beam as everyone SEES it: the light, and the body that turns to look down it
/// (how he rears up behind it is his tag's: `horde::act`). Runs on host and client alike — on a
/// client the boss is a streamed proxy whose `AnubotBeam` is kept in step from BossRec — so a
/// joiner gets the same dodge tell the host does. Must run after whatever placed the boss this
/// frame (enemy_move on the host, drive_boss_proxies on a client).
#[allow(clippy::type_complexity)]
pub fn anubot_beam_visuals(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    mut q_boss: Query<(Entity, &Enemy, &mut Transform, &Boss, &AnubotBeam)>,
    mut q_vis: Query<
        (Entity, &AnubotBeamVis, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>),
        Without<AnubotBeam>,
    >,
) {
    let mut lit: HashMap<Entity, (Vec3, Vec3, u8, f32)> = HashMap::new();
    for (e, enemy, mut tf, boss, beam) in &mut q_boss {
        let up = enemy.dir;
        let heading = beam.heading(up);
        if beam.state > 0 {
            // he comes round to it while it gathers, and may not lag behind it once it burns
            let weight = if beam.state == 2 { 0.6 } else { 2.4 };
            tf.rotation = horde::come_round(tf.rotation, up, heading, weight, time.delta_secs());
        }
        let since = AnubotBeam::state_secs(beam.state, boss.phase) - beam.timer;
        lit.insert(e, (up, heading, beam.state, since));
    }

    // place / colour / show the light
    for (ve, vis, mut tf, mut visibility, mut mat) in &mut q_vis {
        let Some((up, heading, state, since)) = lit.get(&vis.boss).copied() else {
            // Its boss is gone (dead, or a client's proxy reaped): the light goes with it.
            commands.entity(ve).try_despawn();
            continue;
        };
        if state == 0 {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Visible;
        // a third as wide while it only warns; it bursts open as it fires
        let wide = if state == 2 { 0.3 + 0.7 * (since / 0.12).clamp(0.0, 1.0) } else { 0.3 };
        tf.translation = planet.surface_point(up);
        tf.rotation = sphere::frame_quat(up, heading);
        tf.scale = Vec3::new(wide, 1.0, 1.0);
        let want = if state == 2 { &assets.beam_fire_mat } else { &assets.beam_charge_mat };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
    }
}

/// Spawn the (hidden) light that `anubot_beam_visuals` drives for `boss`. Shared by the host's
/// `spawn_boss` and the client's boss proxy, so both build the identical visual.
pub fn spawn_anubot_beam_vis(commands: &mut Commands, meshes: &mut Assets<Mesh>, assets: &EnemyAssets, planet: &CurrentPlanet, boss: Entity) {
    let mut light = |fat| meshes.add(horde::bosses::verdict_beam(planet.radius, BEAM_LENGTH, BEAM_WIDTH, fat));
    commands.spawn((
        AnubotBeamVis { boss, hull: light(0.14) },
        Mesh3d(light(0.0)),
        MeshMaterial3d(assets.beam_charge_mat.clone()),
        Transform::default(),
        Visibility::Hidden,
        StageScoped,
    ));
}

/// DEV (`--dev` only): press B during play to summon the current planet's stage boss
/// immediately (so the Craterpillar is testable without surviving 8+ minutes). Host/solo
/// only — a client summoning a boss would spawn one its host never simulates.
pub fn debug_spawn_boss(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    mut run: ResMut<RunState>,
    q_player: Query<&Player, With<crate::player::LocalPlayer>>,
    q_party: Query<&crate::run::PlayerState, With<Player>>,
    mut banners: MessageWriter<crate::messages::BannerMsg>,
) {
    if !keys.just_pressed(KeyCode::KeyB) {
        return;
    }
    let Ok(p) = q_player.single() else { return };
    let kind = match planet.kind {
        crate::content::planets::PlanetKind::Moon => BossKind::Craterpillar,
        _ => BossKind::Anubot,
    };
    let sc = Scaling::for_run(&run, scaling::living_party(q_party.iter()));
    spawn_boss(&mut commands, &mut meshes, &assets, &planet, p.dir, kind, &sc);
    run.boss_spawned = true;
    banners.write(crate::messages::BannerMsg(format!("[DEV] {} SUMMONED", kind.def().name)));
}

/// Records the Craterpillar head's path and threads its body segments along it;
/// segments deal contact damage and vanish when the head dies.
#[allow(clippy::type_complexity)]
pub fn craterpillar_update(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    q_player: Query<(Entity, &Transform), (With<Player>, Without<CraterpillarSegment>, Without<CraterpillarHead>)>,
    mut set: ParamSet<(
        Query<(Entity, &Transform, &mut CraterpillarHead)>,
        Query<(Entity, &CraterpillarSegment, &mut Transform, &Mesh3d, &MeshMaterial3d<HordeMat>, &bevy::mesh::MeshTag)>,
    )>,
    mut writer: MessageWriter<PlayerHitMsg>,
    mut gone: MessageWriter<crate::orbit::Gone>,
) {
    use std::collections::HashMap;
    let t_now = time.elapsed_secs();
    // 1) extend each head's trail (distance-based so it's framerate-independent)
    let mut snapshots: HashMap<Entity, Vec<Vec3>> = HashMap::new();
    for (e, tf, mut head) in &mut set.p0() {
        let d = tf.translation.normalize_or_zero();
        let need = head.trail.front().map(|f| f.distance(d) * planet.radius > WORM_TRAIL_STEP).unwrap_or(true);
        if need && d != Vec3::ZERO {
            head.trail.push_front(d);
        }
        let cap = WORM_SEGMENTS * WORM_STRIDE + 4;
        while head.trail.len() > cap {
            head.trail.pop_back();
        }
        snapshots.insert(e, head.trail.iter().copied().collect());
    }

    // 2) place segments along their head's trail + contact damage
    let ptf: Vec<(Entity, Vec3)> = q_player.iter().map(|(e, t)| (e, t.translation)).collect();
    for (se, seg, mut stf, mesh, mat, tag) in &mut set.p1() {
        let Some(trail) = snapshots.get(&seg.head) else {
            // The head is gone, so the worm goes: pulled up after it bead by bead.
            gone.write(crate::orbit::Gone {
                mesh: mesh.0.clone(),
                mat: mat.0.clone(),
                tag: tag.clone(),
                pos: stf.translation,
                scale: seg.scale,
                way: Vec3::ZERO,
                heft: crate::orbit::Heft::Elite,
                crit: false,
                tint: crate::bits::GOLD,
                body: crate::bits::lin(BossKind::Craterpillar.def().color),
                wait: ORBIT_HOLD[2] + 0.075 * (seg.idx + 1) as f32,
                net: None,
            });
            commands.entity(se).despawn();
            continue;
        };
        if trail.is_empty() {
            continue;
        }
        let i = (seg.idx * WORM_STRIDE).min(trail.len() - 1);
        let dir = trail[i];
        // ---- undulation: a wave travelling down the body (skill recipe R6).
        // Each segment lags the one ahead by a fixed phase, so the worm ripples
        // instead of sliding along the trail like a flat train.
        let phase = t_now * 3.9 - seg.idx as f32 * 0.8;
        let ripple = phase.sin();
        // Nearly uniform amplitude: a big whip growth down the body reads as FLOPPY
        // (tail flailing loose). A muscular worm holds its shape — barely any growth.
        let whip = 1.0 + seg.idx as f32 * 0.015;
        let lift = ripple * 0.40 * seg.scale * whip;
        let pos = planet.surface_point(dir) + dir * (seg.scale * 0.6 + lift);
        stf.translation = pos;
        // orient along the trail toward the next-newer point
        let ahead = trail[i.saturating_sub(1)];
        let fwd = (planet.surface_point(ahead) - pos).normalize_or_zero();
        let fwd = if fwd == Vec3::ZERO { sphere::tangent_frame(dir).0 } else { fwd };
        let base = sphere::frame_quat(dir, fwd);
        // serpentine: roll into the wave AND yaw side-to-side a quarter-phase later,
        // so the body snakes rather than just bobbing.
        stf.rotation = base
            * Quat::from_rotation_z(ripple * 0.26 * whip)
            * Quat::from_rotation_y((phase - 1.57).sin() * 0.13);
        // squash on the down-beat, stretch on the crest (volume preserved)
        let sy = 1.0 + ripple * 0.12;
        stf.scale = Vec3::new(seg.scale / sy.sqrt(), seg.scale * sy, seg.scale / sy.sqrt());

        {
            for (pe, pp) in ptf.iter().copied() {
                let reach = seg.scale * 0.6 + PLAYER_RADIUS + 0.25;
                if pos.distance_squared(pp) < reach * reach {
                    writer.write(PlayerHitMsg { victim: pe, amount: seg.damage, from: pos, attacker: None });
                }
            }
        }
    }
}

/// How far an astronaut SEEMS to the horde, as a multiplier on the real arc: a Signal Flare
/// carrier (§7) and anyone a Beacon Tick tagged (§9) read closer than they are, so the chase
/// prefers them over a nearer teammate.
pub fn horde_lure(revealed: bool, tracked: bool) -> f32 {
    (if revealed { SIGNAL_FLARE_LURE } else { 1.0 }) * if tracked { TRACKER_LURE } else { 1.0 }
}

/// Which astronaut an enemy at `from` chases: the least lured great-circle distance.
pub fn chase_target(from: Vec3, snaps: &[crate::player::AstronautSnap], lure: &[f32], radius: f32) -> usize {
    (0..snaps.len())
        .min_by(|&a, &b| {
            (sphere::arc_dist(from, snaps[a].dir, radius) * lure[a]).total_cmp(&(sphere::arc_dist(from, snaps[b].dir, radius) * lure[b]))
        })
        .unwrap_or(0)
}

/// Steering + separation + transform write for every enemy. Kinds that steer themselves
/// (`bestiary::SelfSteered`: Rollo, the Sunskimmer, a fleeing Mimic) and anything under the
/// ground are someone else's.
#[allow(clippy::type_complexity)]
pub fn enemy_move(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    hash: Res<SpatialHash>,
    run: Res<RunState>,
    q_player: Query<(Entity, &Player, &crate::run::PlayerState, &Transform, Has<crate::bestiary::Tracked>), Without<Enemy>>,
    mut q: Query<
        (Entity, &mut Enemy, &mut Transform, Has<Stunned>, Has<Boss>, Option<&AnubotBeam>),
        (Without<Buried>, Without<crate::interact::Pot>, Without<crate::bestiary::SelfSteered>),
    >,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // Snapshot BEFORE the mutable loop: reading q_player inside `&mut q` is a B0001
    // conflict, and with up to 1200 enemies this must not be rebuilt per enemy.
    // Downed astronauts are not targets.
    let snaps: Vec<crate::player::AstronautSnap> = q_player
        .iter()
        .filter(|(_, _, ps, ..)| !ps.dead)
        .map(|(e, p, _, tf, _)| crate::player::AstronautSnap { entity: e, dir: p.dir, pos: tf.translation })
        .collect();
    if snaps.is_empty() {
        return;
    }
    // How far each astronaut SEEMS to the horde (Signal Flare, a Beacon Tick's tracker).
    let (lure, tracked): (Vec<f32>, Vec<bool>) = q_player
        .iter()
        .filter(|(_, _, ps, ..)| !ps.dead)
        .map(|(_, _, ps, _, tracked)| (horde_lure(ps.revealed(), tracked), tracked))
        .unzip();
    let t_now = time.elapsed_secs();
    // §4 night risk: the horde is faster on the night side (bosses keep their authored pace)
    let sun = crate::daynight::Sun::of(&run);

    for (entity, mut e, mut tf, stunned, is_boss, beam) in &mut q {
        // Each enemy chases whoever is closest ALONG THE SURFACE (as the lure reads it).
        let pick = chase_target(e.dir, &snaps, &lure, planet.radius);
        let target = snaps[pick];
        let player_dir = target.dir;
        let player_pos = target.pos;
        tick_enemy(&mut e, dt);

        let r = planet.surface(e.dir);
        let night = if is_boss { 1.0 } else { sun.enemy_speed(e.dir) };
        let mut eff_speed = e.speed * (1.0 - e.slow) * night;
        // A tracked astronaut is a beacon: the far horde closes on it faster (§9 Beacon Tick).
        let to_player_arc = sphere::arc_dist(e.dir, player_dir, planet.radius);
        if tracked[pick] && to_player_arc > TRACKER_SPEEDUP_ARC {
            eff_speed *= TRACKER_SPEED_MULT;
        }

        // Ranged kinds hold their preferred distance and strafe; melee beelines.
        let standoff = e.kind.def().standoff;
        let steer_target = if standoff > 0.0 && to_player_arc < standoff {
            let (t, _) = sphere::tangent_frame(e.dir);
            let tangent_to = {
                let v = (player_dir - e.dir * player_dir.dot(e.dir)).normalize_or_zero();
                if v == Vec3::ZERO {
                    t
                } else {
                    v
                }
            };
            let side = tangent_to.cross(e.dir);
            if to_player_arc < standoff * 0.65 {
                // too close: back away along the great circle
                (e.dir * 2.0 - player_dir).normalize()
            } else {
                // in the pocket: circle-strafe
                (e.dir + (tangent_to * 0.2 + side * 0.8) * 0.08).normalize()
            }
        } else {
            player_dir
        };

        // a stunned foe stands reeling (its knockback still carries it, below)
        let angle = if stunned { 0.0 } else { eff_speed * dt / r };
        let mut new_dir = sphere::step_toward(e.dir, steer_target, angle);

        // separation from neighbors (cheap cell lookup)
        let mut push = Vec3::ZERO;
        let mut n = 0;
        for (other, opos) in hash.near(tf.translation, ENEMY_SEPARATION_CELL) {
            if other == entity {
                continue;
            }
            let d = tf.translation - opos;
            let l = d.length();
            if l < e.scale * 0.9 + 0.6 && l > 0.0001 {
                push += d / l;
                n += 1;
            }
            if n >= 6 {
                break;
            }
        }
        if n > 0 {
            let push_t = push - e.dir * push.dot(e.dir);
            new_dir = (new_dir + push_t * (0.35 * dt)).normalize();
        }

        // knockback (world-space tangent impulse decaying)
        if e.knock.length_squared() > 0.001 {
            let (kd, _) = sphere::advance(new_dir, e.knock, r, dt);
            new_dir = kd;
        }

        e.dir = new_dir;
        let look = beam.map_or(player_pos, |b| b.faces(new_dir, tf.translation, player_pos));
        animate_crowd(&mut e, &mut tf, &planet, look, eff_speed, dt, t_now);
    }
}

/// `Enemy::flash` when all that hit it was the tick of a field or a beam: a blink. A blow is 1.
pub const BLINK: f32 = 0.3;

/// `Enemy::flash` a frame later. Never more than half of it goes at once: a joiner is told of a
/// blow in the very frame it starts to fade in, and on a slow machine he neither saw nor heard it.
pub fn fade(flash: f32, dt: f32) -> f32 {
    (flash - (dt * 6.0).min(0.5)).max(0.0)
}

/// The per-frame decays every simulated enemy runs, whoever steers it (`enemy_move`, or a
/// `bestiary` kind's own mover): contact cooldown, hit-flash, slow and knockback.
pub fn tick_enemy(e: &mut Enemy, dt: f32) {
    e.contact_cd = (e.contact_cd - dt).max(0.0);
    e.flash = fade(e.flash, dt);
    e.slow = (e.slow - dt * 0.35).clamp(0.0, 0.9);
    e.knock *= (1.0 - 7.0 * dt).max(0.0);
}

/// Where a crowd body is and which way it faces, shared by the host's simulated horde and a
/// client's streamed proxies so both wear exactly the same gait. Its limbs, its lean and its
/// face are the shader's (`horde::act` reads the `stride` and the facing kept here).
///
/// `eff_speed` is the enemy's current surface speed: integrated locally on the host,
/// finite-differenced from interpolated network positions on a client.
pub fn animate_crowd(
    e: &mut Enemy,
    tf: &mut Transform,
    planet: &CurrentPlanet,
    player_pos: Vec3,
    eff_speed: f32,
    dt: f32,
    t_now: f32,
) {
    let up = e.dir;
    // the gait advances by DISTANCE travelled, so feet always match real motion
    e.stride = (e.stride + eff_speed * dt * horde::STRIDE_RATE) % std::f32::consts::TAU;
    let gait = (e.stride + e.wobble).sin();
    let speed_frac = (eff_speed / 6.0).clamp(0.0, 1.4);

    // Shots and bites are measured from here, so this hop is part of the simulation. (On
    // screen the shader takes it back out and gives a body the bounce its own legs earn:
    // `horde::Hop` must say the same as this.)
    let bob = if e.hover > 0.0 {
        // fliers: stacked sines never visibly loop
        (t_now * 2.2 + e.wobble).sin() * 0.45 + (t_now * 3.7 + e.wobble * 2.0).sin() * 0.16
    } else {
        match e.kind {
            // sprinters BOUND: a big hop arc, twice per stride
            EnemyKind::Sprinter => (gait * 2.0).sin().max(0.0) * 0.55 * e.scale * speed_frac,
            // heavies stomp: shorter, weightier rise
            EnemyKind::Bruiser => (1.0 - gait.abs()) * 0.12 * e.scale * speed_frac,
            // everything else rises between footfalls
            _ => (1.0 - gait.abs()) * 0.20 * e.scale * speed_frac,
        }
    };
    let pos = planet.surface_point(up) + up * (e.hover + bob + e.scale * 0.6);
    tf.translation = pos;
    // the eyes are on its quarry at once; the body takes a moment to come round
    tf.rotation = horde::come_round(tf.rotation, up, player_pos - pos, e.scale, dt);
    tf.scale = Vec3::splat(e.scale);
}

/// Buried burrowers erupt after their telegraph.
pub fn burrower_emerge(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    assets: Res<EnemyAssets>,
    q_player: Query<(Entity, &Transform), With<Player>>,
    mut writer: MessageWriter<PlayerHitMsg>,
    // a tunnelling Trencher wears `Buried` too (every weapon already skips it), but it
    // surfaces on its own terms (`bestiary::trencher_update`)
    mut q: Query<(Entity, &Enemy, &mut Buried, &mut Transform), (Without<Player>, Without<crate::bestiary::Trencher>)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let ppos: Vec<(Entity, Vec3)> = q_player.iter().map(|(e, t)| (e, t.translation)).collect();
    for (e, enemy, mut b, mut tf) in &mut q {
        b.timer -= dt;
        // rumble under the surface
        let depth = (b.timer / BURROW_SECS).clamp(0.0, 1.0);
        tf.translation = planet.surface_point(enemy.dir) - enemy.dir * (depth * 1.2);
        // drill first: it stands on its tail until it is nearly through, then tips over the edge
        // toward whoever is up there
        let near = ppos.iter().map(|p| p.1).min_by(|x, y| x.distance_squared(tf.translation).total_cmp(&y.distance_squared(tf.translation)));
        let level = horde::come_round(Quat::IDENTITY, enemy.dir, near.unwrap_or(Vec3::ZERO) - tf.translation, 1.0, dt);
        tf.rotation = level * Quat::from_rotation_x(1.45 * (depth / 0.45).min(1.0));
        if b.timer <= 0.0 {
            commands.entity(e).remove::<Buried>();
            // eruption damage to anyone standing on top of it
            for (pe, pp) in ppos.iter().copied() {
                if tf.translation.distance(pp) < BURROW_ERUPT_RADIUS {
                    writer.write(PlayerHitMsg { victim: pe, amount: enemy.damage, from: tf.translation, attacker: Some(e) });
                }
            }
            commands.spawn(telegraph_bundle(
                &assets,
                &planet,
                Telegraph { timer: 0.25, max: 0.25, radius: 0.0, damage: 0.0, dir: enemy.dir, ring: false },
            ));
        }
    }
}

/// Touching the swarm hurts.
pub fn enemy_contact(
    time: Res<Time>,
    run: Res<RunState>,
    q_player: Query<(Entity, &Player, &crate::run::PlayerState, &Transform), Without<Enemy>>,
    mut q: Query<(Entity, &mut Enemy, &Transform), (Without<Buried>, Without<Stunned>)>,
    mut writer: MessageWriter<PlayerHitMsg>,
) {
    if time.delta_secs() <= 0.0 {
        return;
    }
    let snaps: Vec<crate::player::AstronautSnap> = q_player
        .iter()
        .filter(|(_, _, ps, _)| !ps.dead)
        .map(|(e, p, _, tf)| crate::player::AstronautSnap { entity: e, dir: p.dir, pos: tf.translation })
        .collect();
    if snaps.is_empty() {
        return;
    }
    for (entity, mut e, tf) in &mut q {
        // no bite at all (a Beacon Tick's touch is `bestiary::tick_latch`'s): a zero hit would
        // still spend the victim's i-frames and shield recharge
        if e.contact_cd > 0.0 || e.speed == 0.0 || e.damage <= 0.0 {
            continue;
        }
        let reach = e.scale * 0.55 + PLAYER_RADIUS + 0.25;
        let Some(victim) = crate::player::nearest_astronaut(e.dir, &snaps, 1.0) else { continue };
        if tf.translation.distance_squared(victim.pos) < reach * reach {
            e.contact_cd = CONTACT_TICK;
            writer.write(PlayerHitMsg {
                victim: victim.entity,
                amount: e.damage,
                from: tf.translation,
                attacker: Some(entity),
            });
        }
    }
}

/// (range m, cooldown s, speed m/s) of the Spitter's glob, the UFO's zap (faster, harder to dodge,
/// from above) and the Lobber's shell (its flight time instead of a speed). `horde::act` reads
/// them too: a body winds up before it shoots.
pub const SPIT: (f32, f32, f32) = (20.0, 2.8, 11.0);
pub const ZAP: (f32, f32, f32) = (15.0, 2.2, 16.0);
pub const MORTAR: (f32, f32, f32) = (24.0, 4.5, 1.6);

/// Spitters lob shots when in range.
pub fn spitter_attack(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    q_player: Query<(Entity, &Player, &crate::run::PlayerState, Has<InStorm>)>,
    mut q: Query<(&Enemy, &mut Spitter, &Transform), (Without<Buried>, Without<Stunned>)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // Anyone hidden in the dust storm is invisible to ranged enemies — per astronaut, so a
    // teammate outside the cell is still a target while you ride it.
    // (a Signal Flare carrier is never hidden: the horde always knows where they are)
    let snaps: Vec<crate::player::AstronautSnap> = q_player
        .iter()
        .filter(|(_, _, ps, hidden)| !ps.dead && (!hidden || ps.revealed()))
        .map(|(e, p, _, _)| crate::player::AstronautSnap { entity: e, dir: p.dir, pos: Vec3::ZERO })
        .collect();
    if snaps.is_empty() {
        return;
    }
    for (e, mut s, tf) in &mut q {
        s.cd -= dt;
        if s.cd > 0.0 {
            continue;
        }
        let Some(player) = crate::player::nearest_astronaut(e.dir, &snaps, planet.radius) else { continue };
        let arc = sphere::arc_dist(e.dir, player.dir, planet.radius);
        let (range, cooldown, speed) = if e.kind == crate::content::enemies::EnemyKind::Ufo { ZAP } else { SPIT };
        if arc < range {
            s.cd = cooldown;
            let to = (player.dir - e.dir * player.dir.dot(e.dir)).normalize_or_zero();
            let heading = (planet.surface_point(player.dir) - tf.translation).normalize_or_zero();
            let heading_t = (heading - e.dir * heading.dot(e.dir)).normalize_or_zero();
            let h = if heading_t == Vec3::ZERO { to } else { heading_t };
            commands.spawn((
                EnemyProjectile { dir: e.dir, heading: h, speed, damage: e.damage, life: 4.0, hover: 1.0 },
                Mesh3d(assets.proj_mesh.clone()),
                MeshMaterial3d(assets.proj_mat.clone()),
                Transform::from_translation(tf.translation),
                StageScoped,
            ));
        }
    }
}

/// Beamers paint the player with a tracking aim line, lock late, then fire a railbolt.
/// HOST-only (it decides and fires); the line itself is drawn by `aim_line_visuals`,
/// which a co-op client also runs on the lines it rebuilt from the hazard lane.
#[allow(clippy::too_many_arguments)]
pub fn beamer_attack(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    q_player: Query<(Entity, &Player, &crate::run::PlayerState, &Transform, Has<InStorm>), Without<Enemy>>,
    // the Longshot Beamer Prime wears a Beamer (for the shared aim line) but aims itself
    mut q: Query<(Entity, &Enemy, &mut Beamer, &Transform, Has<Stunned>), (Without<Buried>, Without<crate::bestiary::PrimeSight>)>,
    q_lines: Query<(Entity, &AimLine)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // (astronaut, hidden in the dust storm)
    let all: Vec<(crate::player::AstronautSnap, bool)> = q_player
        .iter()
        .filter(|(_, _, ps, _, _)| !ps.dead)
        // a Signal Flare carrier is never hidden: the horde always knows where they are
        .map(|(en, p, ps, tf, hidden)| {
            (crate::player::AstronautSnap { entity: en, dir: p.dir, pos: tf.translation }, hidden && !ps.revealed())
        })
        .collect();
    // Only astronauts OUT of the dust can be picked as a new target.
    let visible: Vec<crate::player::AstronautSnap> =
        all.iter().filter(|(_, hidden)| !hidden).map(|(s, _)| *s).collect();
    let drop_line = |commands: &mut Commands, owner: Entity| {
        for (le, line) in q_lines.iter() {
            if line.owner == owner {
                commands.entity(le).try_despawn();
            }
        }
    };

    for (entity, e, mut b, tf, stunned) in &mut q {
        // A stunned beamer loses its lock: the telegraph drops rather than hanging frozen
        // and firing the moment the stun wears off.
        if stunned {
            if b.charging > 0.0 {
                b.charging = 0.0;
                b.target = None;
                drop_line(&mut commands, entity);
            }
            continue;
        }
        // While charging, stay on the LATCHED target (if it still exists); otherwise pick
        // the nearest visible astronaut fresh.
        let latched = b
            .target
            .filter(|_| b.charging > 0.0)
            .and_then(|t| all.iter().copied().find(|(s, _)| s.entity == t));
        if let Some((_, true)) = latched {
            // Its mark ducked into the dust storm: the telegraph was for them, so drop it
            // and hold fire rather than swing the line onto somebody else mid-sweep.
            b.charging = 0.0;
            b.target = None;
            drop_line(&mut commands, entity);
            continue;
        }
        let Some(player) = latched
            .map(|(s, _)| s)
            .or_else(|| crate::player::nearest_astronaut(e.dir, &visible, planet.radius))
        else {
            // nobody to see: an unfinished charge fizzles
            if b.charging > 0.0 {
                b.charging = 0.0;
                b.target = None;
                drop_line(&mut commands, entity);
            }
            continue;
        };
        let ptf = player;
        let arc = sphere::arc_dist(e.dir, player.dir, planet.radius);
        if b.charging > 0.0 {
            b.charging -= dt;
            // track the player until the final quarter second, then hold the lock
            if b.charging > BEAMER_LOCK_SECS {
                let v = ptf.pos - tf.translation;
                let vt = (v - e.dir * v.dot(e.dir)).normalize_or_zero();
                if vt != Vec3::ZERO {
                    b.aim = vt;
                }
            }
            if b.charging <= 0.0 {
                // FIRE
                b.cd = 4.0;
                commands.spawn((
                    EnemyProjectile {
                        dir: e.dir,
                        heading: b.aim,
                        speed: 40.0,
                        damage: e.damage,
                        life: 1.4,
                        hover: 1.0,
                    },
                    Mesh3d(assets.proj_mesh.clone()),
                    MeshMaterial3d(assets.ring_mat.clone()),
                    Transform::from_translation(tf.translation + e.dir * 1.2)
                        .with_scale(Vec3::new(0.5, 0.5, 2.2)),
                    StageScoped,
                ));
                drop_line(&mut commands, entity);
            }
            continue;
        }
        b.cd -= dt;
        if b.cd <= 0.0 && arc < 26.0 {
            b.charging = BEAMER_CHARGE_SECS;
            b.target = Some(player.entity); // commit for the whole telegraph
            let v = ptf.pos - tf.translation;
            b.aim = (v - e.dir * v.dot(e.dir)).normalize_or_zero();
            commands.spawn((
                AimLine { owner: entity, march: 0.0 },
                Mesh3d(assets.aim_mesh.clone()),
                MeshMaterial3d(assets.ring_mat.clone()),
                // zero-scaled until `aim_line_visuals` lays it along the aim
                Transform::from_translation(tf.translation).with_scale(Vec3::ZERO),
                StageScoped,
            ));
        }
    }
}

/// Lay each live aim line from its beamer along the current aim. While the beamer tracks,
/// its dashes march toward the target and the line thickens with the charge; in the final
/// BEAMER_LOCK_SECS they freeze and go fat — "it has stopped aiming, dodge now". Shared by
/// the host and a co-op client, so a joiner reads the exact tell the host would. Lines whose
/// beamer is gone are cleared here.
pub fn aim_line_visuals(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(&Enemy, &Beamer, &mut Transform)>,
    mut q_lines: Query<(Entity, &mut AimLine, &mut Transform), Without<Enemy>>,
) {
    let dt = time.delta_secs();
    // the dish looks where the shot will go, not at whoever has just stepped out of its way
    for (e, b, mut tf) in &mut q {
        if b.charging > 0.0 && b.aim != Vec3::ZERO {
            tf.rotation = sphere::frame_quat(e.dir, b.aim);
        }
    }
    for (le, mut line, mut ltf) in &mut q_lines {
        let Ok((e, b, tf)) = q.get(line.owner) else {
            commands.entity(le).try_despawn();
            continue;
        };
        if b.aim == Vec3::ZERO {
            continue;
        }
        // the Prime's line is longer, its charge and lock its own
        let (len, charge_secs, lock_secs) = if e.kind == EnemyKind::BeamerPrime {
            (PRIME_AIM_LINE_LEN, PRIME_CHARGE_SECS, PRIME_LOCK_SECS)
        } else {
            (AIM_LINE_LEN, BEAMER_CHARGE_SECS, BEAMER_LOCK_SECS)
        };
        let period = len / AIM_DASHES as f32;
        let locked = b.charging <= lock_secs;
        if !locked {
            line.march = (line.march + dt * AIM_DASH_SPEED / period).fract();
        }
        let charge = 1.0 - (b.charging / charge_secs).clamp(0.0, 1.0);
        let width = if locked { 0.26 } else { 0.09 + charge * 0.1 };
        // The dash mesh runs from the origin along local -Z (frame_quat's forward).
        ltf.translation = tf.translation + e.dir * 1.0 + b.aim * (line.march * period);
        ltf.rotation = sphere::frame_quat(e.dir, b.aim);
        ltf.scale = Vec3::new(width, width, len);
    }
}

/// Lobbers mortar the player's position: landing telegraph + arcing shell.
pub fn lobber_attack(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    q_player: Query<(Entity, &Player, &crate::run::PlayerState, Has<InStorm>)>,
    mut q: Query<(&Enemy, &mut Lobber, &Transform), (Without<Buried>, Without<Stunned>)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // can't range anyone through the dust
    // (a Signal Flare carrier is never hidden: the horde always knows where they are)
    let snaps: Vec<crate::player::AstronautSnap> = q_player
        .iter()
        .filter(|(_, _, ps, hidden)| !ps.dead && (!hidden || ps.revealed()))
        .map(|(e, p, _, _)| crate::player::AstronautSnap { entity: e, dir: p.dir, pos: Vec3::ZERO })
        .collect();
    if snaps.is_empty() {
        return;
    }
    for (e, mut l, tf) in &mut q {
        l.cd -= dt;
        if l.cd > 0.0 {
            continue;
        }
        let Some(player) = crate::player::nearest_astronaut(e.dir, &snaps, planet.radius) else { continue };
        let arc = sphere::arc_dist(e.dir, player.dir, planet.radius);
        let (range, cooldown, flight) = MORTAR;
        if arc < range {
            l.cd = cooldown;
            let target = player.dir;
            commands.spawn(telegraph_bundle(
                &assets,
                &planet,
                Telegraph { timer: flight, max: flight, radius: 3.2, damage: e.damage, dir: target, ring: false },
            ));
            commands.spawn((
                MortarShell { from: e.dir, to: target, t: 0.0, dur: flight },
                Mesh3d(assets.proj_mesh.clone()),
                MeshMaterial3d(assets.proj_mat.clone()),
                Transform::from_translation(tf.translation).with_scale(Vec3::splat(1.6)),
                StageScoped,
            ));
        }
    }
}

/// Shells fly a slerp arc with a parabolic height bump; the telegraph lands the hit.
pub fn mortar_shells(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    mut q: Query<(Entity, &mut MortarShell, &mut Transform)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (e, mut s, mut tf) in &mut q {
        s.t += dt / s.dur;
        if s.t >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        let dir = s.from.slerp(s.to, s.t).normalize();
        let peak = 9.0;
        let height = peak * 4.0 * s.t * (1.0 - s.t);
        tf.translation = planet.surface_point(dir) + dir * (1.0 + height);
    }
}

pub fn enemy_projectiles(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    run: Res<RunState>,
    q_player: Query<(Entity, &Transform, &crate::run::PlayerState), With<Player>>,
    mut q: Query<(Entity, &mut EnemyProjectile, &mut Transform, Option<&mut crate::bestiary::CurveShot>), Without<Player>>,
    mut writer: MessageWriter<PlayerHitMsg>,
    particles: Option<Res<ParticleAssets>>,
    mut telemetry: ResMut<crate::bestiary::BestiaryTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // a Beacon is no bullet shield: shots pass over the downed (L18)
    let ppos: Vec<(Entity, Vec3)> = q_player.iter().filter(|(_, _, ps)| !ps.dead).map(|(e, t, _)| (e, t.translation)).collect();
    for (e, mut p, mut tf, curve) in &mut q {
        p.life -= dt;
        if p.life <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        // A Beamer Prime's railbolt flies a line of fire over the curve instead of hugging
        // the ground: any terrain that rises into that line stops it (the hill's shadow).
        let r = match &curve {
            Some(c) => c.radius(),
            None => planet.surface(p.dir) + p.hover,
        };
        let vel = p.heading * p.speed;
        let (nd, nv) = sphere::advance(p.dir, vel, r, dt);
        p.dir = nd;
        p.heading = nv.normalize_or_zero();
        if let Some(mut c) = curve {
            c.flown += p.speed * dt;
            let r = c.radius();
            tf.translation = p.dir * r;
            tf.rotation = sphere::frame_quat(p.dir, p.heading);
            if planet.surface(p.dir) > r - PRIME_BOLT_CLEARANCE {
                if p.damage > 0.0 {
                    telemetry.prime_bolts_shadowed += 1; // the host's own shot, not a client's copy
                }
                if let Some(pa) = &particles {
                    fx::burst(&mut commands, pa, tf.translation, p.dir, Pcolor::Danger, 10, 5.0);
                }
                commands.entity(e).despawn();
                continue;
            }
        } else {
            tf.translation = planet.surface_point(p.dir) + p.dir * p.hover;
        }
        // first astronaut it touches eats it (a shot is consumed by one body)
        if let Some((pe, _)) = ppos
            .iter()
            .copied()
            .find(|(_, pp)| tf.translation.distance_squared(*pp) < 1.1)
        {
            writer.write(PlayerHitMsg { victim: pe, amount: p.damage, from: tf.translation, attacker: None });
            commands.entity(e).despawn();
        }
    }
}

/// Boss specials: expanding slam telegraph + radial projectile bursts.
pub fn boss_attacks(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    // (bosses are immune to stuns; the filter keeps "stunned foes don't attack" universal)
    mut q: Query<(&Enemy, &mut Boss, &Transform), Without<Stunned>>,
    mut sfx: MessageWriter<SfxMsg>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (e, mut boss, tf) in &mut q {
        boss.attack_timer -= dt;
        boss.burst_timer -= dt;
        if boss.attack_timer <= 0.0 {
            boss.attack_timer = 6.5;
            commands.spawn(telegraph_bundle(
                &assets,
                &planet,
                Telegraph { timer: 1.4, max: 1.4, radius: 7.0, damage: e.damage * 1.6, dir: e.dir, ring: true },
            ));
            sfx.write(SfxMsg(Sfx::BossRoar));
        }
        if boss.burst_timer <= 0.0 {
            boss.burst_timer = 9.0;
            let (t, b) = sphere::tangent_frame(e.dir);
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU;
                let h = t * a.cos() + b * a.sin();
                commands.spawn((
                    EnemyProjectile { dir: e.dir, heading: h, speed: 9.0, damage: e.damage * 0.8, life: 5.0, hover: 1.0 },
                    Mesh3d(assets.proj_mesh.clone()),
                    MeshMaterial3d(assets.proj_mat.clone()),
                    Transform::from_translation(tf.translation),
                    StageScoped,
                ));
            }
        }
    }
}

/// Everything a telegraph spawns with, laid flat on the ground at `tg.dir` — shared by the
/// host's attacks and a client's streamed copy, so both draw the same ring in the same place.
pub fn telegraph_bundle(assets: &EnemyAssets, planet: &CurrentPlanet, tg: Telegraph) -> impl Bundle {
    let start = if tg.radius > 0.0 { tg.radius } else { 0.1 };
    (
        Mesh3d(assets.ring_mesh.clone()),
        MeshMaterial3d(assets.ring_mat.clone()),
        ground_decal(planet, tg.dir, TELEGRAPH_LIFT).with_scale(Vec3::splat(start)),
        tg,
        StageScoped,
    )
}

/// A transform lying flat on the ground at `dir` (mesh local XZ = the ground, +Y = up).
pub fn ground_decal(planet: &CurrentPlanet, dir: Vec3, lift: f32) -> Transform {
    Transform::from_translation(planet.surface_point(dir) + dir * lift)
        .with_rotation(sphere::frame_quat(dir, sphere::tangent_frame(dir).0))
}

/// Start a Burrower's crack decal (host at spawn, client from the hazard lane). Its spin is
/// hashed from where it is, so two machines draw the same crack.
pub fn spawn_crack_decal(commands: &mut Commands, assets: &EnemyAssets, planet: &CurrentPlanet, dir: Vec3, secs: f32) -> Entity {
    let spin = ((dir.x * 37.13 + dir.y * 11.7 + dir.z * 91.71).fract().abs()) * std::f32::consts::TAU;
    let mut tf = ground_decal(planet, dir, 0.12);
    tf.rotation *= Quat::from_rotation_y(spin);
    commands
        .spawn((
            CrackDecal { dir, timer: secs, max: secs },
            Mesh3d(assets.crack_mesh.clone()),
            MeshMaterial3d(assets.ring_mat.clone()),
            tf.with_scale(Vec3::new(0.2 * BURROW_ERUPT_RADIUS, 1.0, 0.2 * BURROW_ERUPT_RADIUS)),
            StageScoped,
        ))
        .id()
}

/// Cracks race outward from the burrow and creep to the eruption's full reach just as it
/// breaks the surface. Runs everywhere a crack can exist (host, client, headless).
pub fn crack_decals(mut commands: Commands, time: Res<Time>, mut q: Query<(Entity, &mut CrackDecal, &mut Transform)>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (e, mut c, mut tf) in &mut q {
        c.timer -= dt;
        if c.timer <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let t = 1.0 - (c.timer / c.max).clamp(0.0, 1.0);
        let reach = BURROW_ERUPT_RADIUS * (0.2 + 0.8 * (1.0 - (1.0 - t) * (1.0 - t)));
        tf.scale = Vec3::new(reach, 1.0, reach);
    }
}

/// Telegraphs mark their TRUE lethal edge from the first frame and pulse inward from it,
/// faster as impact nears (a rising chirp, held under 3/s in photosensitivity mode), then
/// detonate against every astronaut. The eruption pop (radius 0) just blooms outward. The
/// fill that counts down to impact is presentation (`animate_hazard_decor`).
#[allow(clippy::too_many_arguments)]
pub fn telegraphs(
    mut commands: Commands,
    time: Res<Time>,
    save: Res<crate::save::MetaSave>,
    mut shake: ResMut<Shake>,
    particles: Option<Res<ParticleAssets>>,
    q_player: Query<(Entity, &Transform, Has<crate::player::LocalPlayer>), With<Player>>,
    mut q: Query<(Entity, &mut Telegraph, &mut Transform), Without<Player>>,
    mut writer: MessageWriter<PlayerHitMsg>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let (f0, f1) = if save.accessibility.photosensitive {
        (TELEGRAPH_PULSE_HZ.0.min(TELEGRAPH_PULSE_HZ_PHOTO), TELEGRAPH_PULSE_HZ_PHOTO)
    } else {
        TELEGRAPH_PULSE_HZ
    };
    let ppos: Vec<(Entity, Vec3)> = q_player.iter().map(|(e, t, _)| (e, t.translation)).collect();
    let me = q_player.iter().find(|(_, _, local)| *local).map(|(_, t, _)| t.translation);
    for (e, mut tg, mut tf) in &mut q {
        tg.timer -= dt;
        let t = 1.0 - (tg.timer / tg.max).clamp(0.0, 1.0);
        if tg.radius > 0.0 {
            // phase of a chirp whose rate ramps f0 -> f1 across the telegraph's life
            let phase = std::f32::consts::TAU * tg.max * (f0 * t + (f1 - f0) * t * t * 0.5);
            // inward only: the ring never draws the lethal edge further out than it is
            let pulse = 1.0 - TELEGRAPH_PULSE_AMP * (0.5 + 0.5 * phase.sin());
            tf.scale = Vec3::splat(tg.radius * pulse);
        } else {
            tf.scale = Vec3::splat(0.1 + t * 0.6);
        }
        if tg.timer <= 0.0 {
            if tg.damage > 0.0 {
                for (pe, pp) in ppos.iter().copied() {
                    let d = tf.translation.distance(pp);
                    let hit = if tg.ring {
                        d < tg.radius + 1.0 && d > tg.radius * SLAM_SAFE_FRACTION
                    } else {
                        d < tg.radius + 0.6
                    };
                    if hit {
                        writer.write(PlayerHitMsg { victim: pe, amount: tg.damage, from: tf.translation, attacker: None });
                    }
                }
                // §13 budget: an elite/boss slam kicks 0.22–0.35 (a boss's ring slam the
                // most), fading out with distance — a mortar across the planet shakes nothing
                if let Some(me) = me {
                    let near = (1.0 - tf.translation.distance(me) / SHAKE_ENEMY_SLAM_FALLOFF).clamp(0.0, 1.0);
                    let kick = if tg.ring { SHAKE_ENEMY_SLAM_MAX } else { SHAKE_ENEMY_SLAM_MIN };
                    shake.add(kick * near);
                }
                if let Some(pa) = &particles {
                    fx::burst(&mut commands, pa, tf.translation, tg.dir, Pcolor::Danger, 18, 9.0);
                }
            }
            commands.entity(e).despawn();
        }
    }
}

/// PRESENTATION: give each new hazard the parts that let it read without color (§13) — a
/// fill that sweeps out to the lethal edge by impact, a slam's inner safe ring — and, in
/// high-contrast mode, a white outline hull on every telegraph, aim line, crack, shot and
/// the verdict beam. Children, so they move, scale and despawn with their hazard; there are
/// at most a few dozen hazards alive, never one per crowd enemy. Toggling high contrast
/// mid-run (pause menu) outlines, or strips, every hazard already standing.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn decorate_hazards(
    mut commands: Commands,
    assets: Res<EnemyAssets>,
    save: Res<crate::save::MetaSave>,
    tels: Query<(Entity, Ref<Telegraph>)>,
    lines: Query<(Entity, Ref<AimLine>)>,
    cracks: Query<(Entity, Ref<CrackDecal>)>,
    shots: Query<(Entity, Option<Ref<EnemyProjectile>>, Option<Ref<MortarShell>>), Or<(With<EnemyProjectile>, With<MortarShell>)>>,
    beams: Query<(Entity, Ref<AnubotBeamVis>)>,
    decor: Query<(Entity, &HazardDecor)>,
    mut last_hc: Local<Option<bool>>,
) {
    let hc = save.accessibility.high_contrast;
    let toggled = last_hc.is_some_and(|was| was != hc);
    *last_hc = Some(hc);
    if toggled && !hc {
        for (e, d) in &decor {
            if *d == HazardDecor::Outline {
                commands.entity(e).try_despawn();
            }
        }
    }
    // a hazard gets an outline when it appears, or when outlines were just switched on
    let wants_outline = |added: bool| hc && (added || toggled);
    let outline = |mesh: &Handle<Mesh>, tf: Transform| {
        (HazardDecor::Outline, Mesh3d(mesh.clone()), MeshMaterial3d(assets.outline_mat.clone()), tf)
    };
    for (e, tg) in &tels {
        let added = tg.is_added();
        if !added && !wants_outline(false) {
            continue;
        }
        // `get_entity`: a hazard can be retired in the very frame it is first seen here.
        let Ok(mut ec) = commands.get_entity(e) else { continue };
        let safe = Transform::from_scale(Vec3::splat(SLAM_SAFE_FRACTION));
        ec.with_children(|c| {
            if added && tg.radius > 0.0 {
                if tg.ring {
                    c.spawn((HazardDecor::SafeRing, Mesh3d(assets.ring_mesh.clone()), MeshMaterial3d(assets.ring_mat.clone()), safe));
                    c.spawn((HazardDecor::Sweep, Mesh3d(assets.ring_mesh.clone()), MeshMaterial3d(assets.ring_mat.clone()), safe));
                } else {
                    c.spawn((
                        HazardDecor::Sweep,
                        Mesh3d(assets.disc_mesh.clone()),
                        MeshMaterial3d(assets.ring_fill_mat.clone()),
                        Transform::from_scale(Vec3::new(0.0, 1.0, 0.0)),
                    ));
                }
            }
            if wants_outline(added) {
                c.spawn(outline(&assets.ring_outline_mesh, Transform::IDENTITY));
                if tg.radius > 0.0 && tg.ring {
                    c.spawn(outline(&assets.ring_outline_mesh, safe));
                }
            }
        });
    }
    if !hc {
        return;
    }
    let beams: Vec<(Entity, bool, Handle<Mesh>)> = beams.iter().map(|(e, r)| (e, r.is_added(), r.hull.clone())).collect();
    let hulls = lines
        .iter()
        .map(|(e, r)| (e, r.is_added(), &assets.aim_outline_mesh, Transform::IDENTITY))
        .chain(cracks.iter().map(|(e, r)| (e, r.is_added(), &assets.crack_outline_mesh, Transform::IDENTITY)))
        .chain(shots.iter().map(|(e, p, m)| {
            let added = p.is_some_and(|r| r.is_added()) || m.is_some_and(|r| r.is_added());
            (e, added, &assets.proj_outline_mesh, Transform::IDENTITY)
        }))
        .chain(beams.iter().map(|(e, added, hull)| (*e, *added, hull, Transform::IDENTITY)));
    for (e, added, mesh, tf) in hulls {
        if !wants_outline(added) {
            continue;
        }
        let Ok(mut ec) = commands.get_entity(e) else { continue };
        ec.with_children(|c| {
            c.spawn(outline(mesh, tf));
        });
    }
}

/// PRESENTATION: sweep each telegraph's fill out toward the lethal edge as impact nears —
/// the countdown, told by motion. A disc fills from the center; a slam's band fills from
/// its safe inner edge outward.
pub fn animate_hazard_decor(
    q_tel: Query<(&Telegraph, &Children)>,
    mut q_decor: Query<(&HazardDecor, &mut Transform), Without<Telegraph>>,
) {
    for (tg, children) in &q_tel {
        let t = 1.0 - (tg.timer / tg.max).clamp(0.0, 1.0);
        for child in children.iter() {
            let Ok((decor, mut tf)) = q_decor.get_mut(child) else { continue };
            if *decor != HazardDecor::Sweep {
                continue;
            }
            tf.scale = if tg.ring {
                Vec3::splat(SLAM_SAFE_FRACTION + (1.0 - SLAM_SAFE_FRACTION) * t)
            } else {
                Vec3::new(t, 1.0, t)
            };
        }
    }
}

/// What the horde throws: a ball that would like to be a burr. (White: the palette colours it.)
fn barb() -> Mesh {
    let mut m = crate::meshkit::MeshData::new();
    m.add_ellipsoid(Vec3::splat(0.21), 2, Transform::IDENTITY, Color::srgb(0.80, 0.80, 0.80));
    for d in sphere::fib_sphere(9) {
        let up = Quat::from_rotation_arc(Vec3::Y, d);
        m.add_cone(0.085, 0.20, 7, Transform::from_translation(d * 0.27).with_rotation(up), Color::WHITE);
    }
    m.build()
}

/// PRESENTATION: put the danger materials in the viewer's palette, and the horde's own paint
/// (what glows red as it winds up, how white a hit flashes) at the viewer's settings. The
/// materials are shared handles, so recoloring every telegraph, shot and beam on the planet is a
/// handful of asset writes — no per-entity work. The hazards are unlit, so it is the base color
/// that carries both the hue and the brightness.
pub fn apply_danger_palette(
    save: Res<crate::save::MetaSave>,
    assets: Option<Res<EnemyAssets>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut bodies: ResMut<Assets<HordeMat>>,
    mut applied: Local<Option<Taste>>,
) {
    let want = Taste::of(&save);
    if *applied == Some(want) {
        return;
    }
    let Some(assets) = assets else { return };
    let targets = [&assets.ring_mat, &assets.ring_fill_mat, &assets.proj_mat, &assets.beam_charge_mat, &assets.beam_fire_mat];
    for (handle, base) in targets.into_iter().zip(danger_looks(want.palette)) {
        if let Some(m) = materials.get_mut(handle) {
            m.base_color = base;
        }
    }
    for handle in [&assets.horde_mat, &assets.ghost_night_mat, &assets.edge_mat] {
        if let Some(m) = bodies.get_mut(handle) {
            want.paint(m);
        }
    }
    *applied = Some(want);
}
