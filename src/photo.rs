//! Photo mode (`--dev --autodrop --photo LIST`): the game takes its own pictures.
//!
//! A windowed test run photographs whatever the bot happens to be looking at, which is no
//! way to judge a world: this walks a list of named shots instead. Each one poses the camera
//! (after `player::camera_rig`, so the game's own camera never knows), the astronaut and the
//! sun, waits for the light to settle, times a few frames, saves a PNG and moves on; the app
//! quits after the last. No horde, no HUD, nobody dies.
//!
//! LIST is comma-separated; a shot is `NAME[:ARG][@WHEN]`:
//!
//! | shot | what it frames |
//! |---|---|
//! | `space[:DEG]` | the whole planet, DEG degrees round from its face, always in the best light the sun gives that side; `space@dusk` is half lit, `space@night` the halo |
//! | `crash` / `crashlow` | the crash site from the game's camera / from a low tripod |
//! | `noon` `dusk` `night` | the game's camera where the sun stands high / on the terminator / deep below |
//! | `play:N` | the game's camera at the Nth of 24 spots spread over the world: random gameplay frames |
//! | `earth` / `sun` | a low horizon with the Earth / the sun standing over it |
//! | `look:NAME` | a landmark (`planet::Landmarks`) by name prefix; `look:?` logs the names |
//! | `chest` `mimic` `cache` `shady` `greed` `magnet` `moai` `microwave` `cage` `charge` `pot` `silver` `teleporter` | the nearest one of those, close up. `:ARG` is degrees round from the lit side, or how it is: `open`, `spent`, `60%` (a ring filling) |
//! | `rail` | the nearest end of a Grind-Line |
//! | `plant` | the nearest thorn bush or spore cap; `plant:near` with somebody standing too close to it |
//! | `crawl[:60%]` | The Static under the crust, that far on (Dark Moon; whole: erupting) |
//! | `storm[:M]` | a dust storm, from M metres off the middle of it (Mars; 36: outside, 8: in it) |
//! | `at:X/Y/Z[/HEADING]` | the game's camera at that direction from the core |
//! | `way[:M]` | the game's camera, M metres short of the front door |
//! | `all` / `walk` | the contact sheet: a bit of everything / eight `play` frames over the day |
//!
//! `@noon|morning|dusk|night` turns the sun until it stands so over the shot. `--seed N`
//! fixes the layout. Each shot logs `PHOTO <name> wall_ms= cpu_ms= meshes=`: the CPU time of
//! the whole process per frame is what survives a busy machine, so that is the number to
//! compare between two builds: with `--photo-time` (no pictures, no waiting), the same place
//! named six times over, and the two builds taking turns.
//!
//! Dev-only and host/solo-only (it moves the sun and the astronaut); presentation, so it is
//! not registered in `headless.rs`.

use crate::config::*;
use crate::daynight::{self, Sun};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player, PlayerRig};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use std::f32::consts::TAU;

/// Frames a pose is held before it is timed, and how many are timed. The ambient eases to a
/// new time of day, so the settle has to outlast that at the few fps software rendering runs.
const SETTLE_FRAMES: u32 = 12;
const TIMED_FRAMES: u32 = 6;
/// The same for `--photo-quick`: enough for the light to get there, too few to time anything by.
const QUICK_FRAMES: (u32, u32) = (6, 1);
/// The same for `--photo-time`, which saves no pictures either: packing one up costs as much as a
/// frame, and lands on the next shot's bill.
const CLOCK_FRAMES: (u32, u32) = (6, 6);
/// The first shot also waits out pipeline compilation (a material draws nothing until then).
const WARMUP_SECS: f32 = 5.0;

/// When the pose is taken: whatever depends on where the camera ends up comes after.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Posing;

pub struct PhotoPlugin;

impl Plugin for PhotoPlugin {
    fn build(&self, app: &mut App) {
        if !crate::dev_flag("--photo") {
            return;
        }
        app.insert_resource(PhotoRoll::from_args())
            .init_resource::<crate::planet::Landmarks>()
            .add_systems(Startup, cut_the_paper)
            .add_systems(Update, (hush_world, stage_props.after(crate::gimmicks::crawl_sim).before(crate::gimmicks::crawl_visuals)).run_if(in_state(crate::AppState::InRun)))
            .add_systems(
                PostUpdate,
                (take_photos.in_set(Posing), hide_ui)
                    .chain()
                    .after(crate::player::camera_rig)
                    .before(TransformSystems::Propagate)
                    // the lens is read into the projection matrix there
                    .before(bevy::camera::CameraUpdateSystems)
                    .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate)
                    .run_if(in_state(crate::AppState::InRun)),
            );
    }
}

#[derive(Resource)]
struct PhotoRoll {
    shots: Vec<String>,
    out: String,
    at: usize,
    /// Frames into the current shot; the pose is taken at 0.
    frame: u32,
    waited: f32,
    pose: Option<Pose>,
    wall: f32,
    cpu0: f64,
    /// Frames to settle and frames to time, and what the first shot waits for on top.
    frames: (u32, u32),
    warmup: f32,
    /// Timing, not photographing.
    clock: bool,
}

/// Where one shot stands: the camera, and the astronaut in it (if they are in it).
#[derive(Clone, Copy)]
struct Pose {
    eye: Vec3,
    look: Vec3,
    up: Vec3,
    fov_deg: f32,
    /// Where the astronaut stands and which way they face; `None` hides them.
    hero: Option<(Vec3, Vec3)>,
    sun_phase: f32,
}

impl PhotoRoll {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let arg = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
        let list = arg("--photo").unwrap_or_else(|| "all".into());
        let mut shots = Vec::new();
        for s in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            match s {
                "all" => shots.extend(
                    "space,space:75,space:180,space:75@dusk,crash,crashlow,earth@dusk,noon,dusk,night,play:3,play:7@dusk,play:12@morning,play:18@night"
                        .split(',')
                        .map(String::from),
                ),
                "walk" => shots.extend(
                    "play:1,play:4@morning,play:8@dusk,play:11,play:14@night,play:17@morning,play:20@dusk,play:22"
                        .split(',')
                        .map(String::from),
                ),
                s => shots.push(s.to_string()),
            }
        }
        let out = arg("--photo-out").unwrap_or_else(|| {
            let dir = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
            format!("{dir}/photo")
        });
        info!("PHOTO roll of {}: {}", shots.len(), shots.join(" "));
        let has = |f: &str| args.iter().any(|a| a == f);
        let clock = has("--photo-time");
        let (frames, warmup) = match (has("--photo-quick"), clock) {
            (_, true) => (CLOCK_FRAMES, 1.0),
            (true, _) => (QUICK_FRAMES, 1.0),
            _ => ((SETTLE_FRAMES, TIMED_FRAMES), WARMUP_SECS),
        };
        Self { shots, out, at: 0, frame: 0, waited: 0.0, pose: None, wall: 0.0, cpu0: 0.0, frames, warmup, clock }
    }
}

/// CPU seconds this process has burned, every thread of it (0 where /proc does not exist).
pub(crate) fn cpu_seconds() -> f64 {
    let Ok(s) = std::fs::read_to_string("/proc/self/stat") else { return 0.0 };
    // the command name can hold spaces: count fields from after its closing bracket
    let Some(rest) = s.rsplit(')').next() else { return 0.0 };
    let f: Vec<&str> = rest.split_whitespace().collect();
    let ticks = |i: usize| f.get(i).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
    (ticks(11) + ticks(12)) / 100.0
}

/// No horde, no damage: the picture is of the world.
#[allow(clippy::type_complexity)]
fn hush_world(
    mut commands: Commands,
    mut director: ResMut<crate::enemies::Director>,
    mut q: Query<&mut PlayerState>,
    crowd: Query<Entity, (With<crate::enemies::Enemy>, Without<crate::interact::Pot>)>,
) {
    director.spawn_bank = -1.0e6;
    director.elite_timer = 1.0e6;
    for mut ps in &mut q {
        ps.iframes = 1.0;
        for w in &mut ps.weapons {
            w.cd = 9.0;
        }
    }
    for e in &crowd {
        commands.entity(e).try_despawn();
    }
}

/// `--photo-size WxH`: thumbnails for a contact sheet, or something to hang on a wall.
fn cut_the_paper(mut window: Query<&mut Window, With<bevy::window::PrimaryWindow>>) {
    let args: Vec<String> = std::env::args().collect();
    let size = args.iter().position(|a| a == "--photo-size").and_then(|i| args.get(i + 1)).and_then(|s| s.split_once('x'));
    if let (Some((Ok(w), Ok(h))), Ok(mut window)) = (size.map(|(w, h)| (w.parse::<f32>(), h.parse::<f32>())), window.single_mut()) {
        window.resolution.set(w.clamp(160.0, 7680.0), h.clamp(90.0, 4320.0));
    }
}

/// Things as they are while or after somebody uses them, for their portraits (`chest:open`,
/// `cage:spent`, `charge:60%`): the rules' side of it is faked, and the look follows.
fn stage_props(
    roll: Res<PhotoRoll>,
    planet: Res<CurrentPlanet>,
    mut run: ResMut<RunState>,
    mut things: Query<(Entity, &Transform, &mut crate::interact::Interactable)>,
    mut rings: Query<&mut crate::interact::ChargeShrine>,
    mut panel: ResMut<crate::interact::ChestPanel>,
    (mut crawl, mut storm): (ResMut<crate::gimmicks::Crawl>, ResMut<crate::events_world::DustStorm>),
) {
    // the two that only turn up late in a stage
    let wanted = |name: &str| roll.shots.iter().any(|s| s.starts_with(name));
    if !run.teleporter_open && wanted("teleporter") {
        run.teleporter_open = true;
    }
    if run.reward_chest.is_none() && wanted("cache") {
        run.reward_chest = Some(sphere::offset_dir(Vec3::Y, Vec3::Z, 22.0, planet.radius));
    }
    let shot = roll.shots.get(roll.at).map_or("", |s| s.as_str());
    let how = shot.split('@').next().and_then(|s| s.split_once(':')).map_or("", |(_, h)| h);
    let look = roll.pose.map(|p| p.look);
    for (_, _, mut it) in &mut things {
        if it.used != (how == "spent") {
            it.used = how == "spent";
            // (his is spent when his stock is)
            it.stock.iter_mut().for_each(|s| s.3 = how == "spent");
        }
    }
    let near = |look: Vec3| things.iter().min_by(|a, b| a.1.translation.distance_squared(look).total_cmp(&b.1.translation.distance_squared(look))).map(|t| t.0);
    panel.open = how == "open" && roll.frame > 0;
    panel.chest = look.filter(|_| panel.open).and_then(near);
    let full = how.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()).unwrap_or(0.0) * 0.01;
    for mut r in &mut rings {
        (r.progress, r.done) = (full, full >= 1.0);
    }
    if shot.starts_with("crawl") {
        crawl.sites = vec![crate::gimmicks::CrawlSite { dir: crawl_spot(&planet), mass: if full > 0.0 { full } else { 1.1 } }];
    }
    if shot.starts_with("storm") && planet.kind == crate::content::planets::PlanetKind::Mars {
        let dir = storm_spot(&planet);
        *storm = crate::events_world::DustStorm { active: true, dir, radius: 24.0, heading: sphere::tangent_frame(dir).0, timer: 9.0, spawned_vis: true, ..default() };
    }
}

/// Where the photographs want a dust storm: out in the open, past the gate.
fn storm_spot(planet: &CurrentPlanet) -> Vec3 {
    sphere::offset_dir(Vec3::Y, Vec3::new(0.5, 0.0, -0.8).normalize(), 58.0, planet.radius)
}

/// Where the photographs want The Static: out ahead of the crash site.
fn crawl_spot(planet: &CurrentPlanet) -> Vec3 {
    sphere::offset_dir(Vec3::Y, Vec3::NEG_Z, 11.0, planet.radius)
}

fn hide_ui(mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>, Without<crate::picture::Frame>)>) {
    for mut v in &mut roots {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
}

/// Everything a pose is worked out from.
struct Scene<'a> {
    planet: &'a CurrentPlanet,
    run: &'a RunState,
    marks: &'a crate::planet::Landmarks,
    /// (name, direction, size) of every interactable standing
    things: Vec<(&'static str, Vec3, f32)>,
}

impl Scene<'_> {
    /// The phase that puts the sun nearest `up` (sun · up) over `dir`: its path over a spot
    /// is one circle, so the nearest is the best there is.
    fn phase_for(&self, dir: Vec3, up: f32) -> f32 {
        (0..720)
            .map(|i| i as f32 / 720.0 * TAU)
            .min_by(|a, b| {
                let miss = |p: f32| (daynight::sunward(self.planet.kind, p).dot(dir) - up).abs();
                miss(*a).total_cmp(&miss(*b))
            })
            .unwrap_or(0.0)
    }

    /// The game's own framing of an astronaut at `dir` looking along `fwd`.
    fn game_view(&self, dir: Vec3, fwd: Vec3, pitch: f32, sun_phase: f32) -> Pose {
        let fwd = (fwd - dir * fwd.dot(dir)).normalize_or(sphere::tangent_frame(dir).0);
        let focus = self.planet.surface_point(dir) + dir * PLAYER_HEIGHT;
        let (eye, look) = crate::player::chase_pose(focus, dir, fwd, CAM_DISTANCE * self.planet.kind.def().view, pitch);
        Pose { eye: self.clear_of_ground(eye, 1.2), look, up: dir, fov_deg: CAM_FOV_DEG, hero: Some((dir, fwd)), sun_phase }
    }

    fn clear_of_ground(&self, eye: Vec3, by: f32) -> Vec3 {
        let d = eye.normalize_or(Vec3::Y);
        d * eye.length().max(self.planet.surface(d) + by)
    }

    /// A tripod `back` metres off a thing at `dir` with height `tall`, `side` radians round
    /// from the sunlit side, so what it shows is lit.
    fn close_up(&self, dir: Vec3, tall: f32, back: f32, sun_phase: f32, side: f32, hero: bool) -> Pose {
        let sun = daynight::sunward(self.planet.kind, sun_phase);
        let toward = (sun - dir * sun.dot(dir)).normalize_or(sphere::tangent_frame(dir).0);
        let ground = self.planet.surface_point(dir);
        let at = |side: f32, lift: f32| {
            let out = Quat::from_axis_angle(dir, side) * toward;
            let foot = sphere::offset_dir(dir, out, back, self.planet.radius);
            (out, self.clear_of_ground(self.planet.surface_point(foot) + foot * (tall * 0.55 + 0.7 + lift), 0.7))
        };
        // from the side asked for, unless a crater's lip is in the way: then from a bit higher,
        // or a bit further round
        let clear = |eye: Vec3| {
            let foot = ground + dir * 0.25;
            (1..24).all(|k| {
                let q = eye.lerp(foot, k as f32 / 24.0);
                q.length() > self.planet.surface(q.normalize()) + 0.05
            })
        };
        let (out, eye) = [0.0f32, 0.45, -0.45, 0.9, -0.9]
            .iter()
            .flat_map(|round| [0.0f32, 1.0].map(|lift| at(side + round, lift)))
            .find(|(_, eye)| clear(*eye))
            .unwrap_or_else(|| at(side, 3.0));
        let beside = sphere::offset_dir(dir, Quat::from_axis_angle(dir, 0.9) * out, (tall * 0.45).max(1.7), self.planet.radius);
        Pose {
            eye,
            look: ground + dir * tall * 0.5,
            up: dir,
            fov_deg: 46.0,
            hero: hero.then(|| (beside, (eye - ground).normalize_or(out))),
            sun_phase,
        }
    }

    fn pose(&self, shot: &str) -> Option<Pose> {
        let (body, when) = shot.split_once('@').map(|(a, b)| (a, Some(b))).unwrap_or((shot, None));
        let (name, arg) = body.split_once(':').map(|(a, b)| (a, Some(b))).unwrap_or((body, None));
        let num = |d: f32| arg.and_then(|a| a.parse::<f32>().ok()).unwrap_or(d);
        // how high the sun should stand (sun · up); the same three heights `--warp` uses
        let height = when.map(|w| match w {
            "noon" => 0.85,
            "morning" => 0.5,
            "dusk" => 0.12,
            _ => -0.8,
        });
        let phase = |dir: Vec3, default: f32| self.phase_for(dir, height.unwrap_or(default));
        let sun_now = Sun::of(self.run).toward;
        Some(match name {
            "space" => {
                // look the world in the face, or DEG degrees round from it, by the best light
                // the run's sun ever puts there: over the left shoulder
                let (face, brow) = self.planet.terrain.relief.face;
                let out = Quat::from_axis_angle(brow, num(0.0).to_radians()) * face;
                let left = brow.cross(out);
                let key = (out * 0.62 + brow * 0.52 - left * 0.58).normalize();
                let want = when.map(|w| if w == "night" { -out } else if w == "dusk" { -left } else { key }).unwrap_or(key);
                let p = (0..240)
                    .map(|i| i as f32 / 240.0 * std::f32::consts::TAU)
                    .max_by(|a, b| {
                        let s = |p: f32| daynight::sunward(self.planet.kind, p).dot(want);
                        s(*a).total_cmp(&s(*b))
                    })
                    .unwrap_or(0.0);
                let fov = 36.0f32;
                let dist = self.planet.radius / (fov.to_radians() * 0.5 * 0.76).sin();
                Pose { eye: out * dist, look: Vec3::ZERO, up: Quat::from_axis_angle(out, 0.12) * brow, fov_deg: fov, hero: None, sun_phase: p }
            }
            "crash" => {
                // the first frame of the stage; `crash:DEG` turns round
                let p = when.map(|_| phase(Vec3::Y, 0.8)).unwrap_or(0.0);
                self.game_view(Vec3::Y, Quat::from_axis_angle(Vec3::Y, -num(0.0).to_radians()) * Vec3::NEG_Z, CAM_PITCH, p)
            }
            "crashlow" => {
                let p = phase(Vec3::Y, 0.6);
                self.close_up(Vec3::Y, 3.2, 11.0, p, num(0.7), false)
            }
            "noon" | "dusk" | "night" => {
                let up = match name {
                    "noon" => 0.85,
                    "dusk" => 0.12,
                    _ => -0.8,
                };
                let across = sphere::tangent_frame(sun_now).0;
                let dir = (sun_now * up + across * (1.0f32 - up * up).sqrt()).normalize();
                self.game_view(dir, dir * sun_now.dot(dir) - sun_now, CAM_PITCH, self.run.sun_phase)
            }
            "play" => {
                let n = num(0.0) as usize;
                let dir = sphere::fib_sphere(24).nth(n % 24).unwrap_or(Vec3::Y);
                let heading = Quat::from_axis_angle(dir, n as f32 * 2.4) * sphere::tangent_frame(dir).0;
                self.game_view(dir, heading, CAM_PITCH - 0.10 * (n % 3) as f32, phase(dir, 0.7))
            }
            "earth" | "sun" => {
                // stand where the body hangs 14 degrees up, and look at it over the horizon
                let p = when.map(|_| phase(Vec3::Y, 0.3)).unwrap_or(0.35);
                let body = if name == "earth" { daynight::earth_dir() } else { daynight::sunward(self.planet.kind, p) };
                let elev = num(14.0).to_radians();
                let t = (Vec3::Y - body * body.y).normalize_or(sphere::tangent_frame(body).0);
                let dir = (body * elev.sin() + t * elev.cos()).normalize();
                let p = if name == "earth" { when.map(|_| phase(dir, 0.5)).unwrap_or(0.0) } else { p };
                let fwd = (body - dir * body.dot(dir)).normalize_or(Vec3::X);
                let mut v = self.game_view(dir, fwd, 0.16, p);
                v.look = v.eye + (fwd + dir * 0.12) * 20.0;
                v
            }
            "crawl" => {
                let d = crawl_spot(self.planet);
                let back = sphere::offset_dir(d, Vec3::Z - d * d.z, 7.5, self.planet.radius);
                self.game_view(back, d - back, CAM_PITCH, phase(d, 0.12))
            }
            "storm" => {
                let d = storm_spot(self.planet);
                let back = sphere::offset_dir(d, (Vec3::Y - d * d.y).normalize_or(Vec3::X), num(36.0), self.planet.radius);
                self.game_view(back, d - back, CAM_PITCH - 0.12, phase(d, 0.6))
            }
            "at" => {
                let v: Vec<f32> = arg.unwrap_or("0/1/0").split('/').filter_map(|x| x.parse().ok()).collect();
                let dir = Vec3::new(*v.first()?, *v.get(1)?, *v.get(2)?).normalize_or(Vec3::Y);
                let h = v.get(3).copied().unwrap_or(0.0).to_radians();
                self.game_view(dir, Quat::from_axis_angle(dir, h) * sphere::tangent_frame(dir).0, CAM_PITCH, phase(dir, 0.7))
            }
            // on his way to the door (`door`), so many metres off
            "way" => {
                let (door, r) = (crate::door::stands(self.planet.kind), self.planet.radius);
                let d = sphere::offset_dir(door, crate::door::front(self.planet.kind), arg.and_then(|a| a.parse().ok()).unwrap_or(14.0), r);
                self.game_view(d, door - d, CAM_PITCH, phase(d, 0.7))
            }
            "look" => {
                // `look:NAME[/SIDE]`: SIDE degrees round from the lit side
                let mut it = arg.unwrap_or("?").split('/');
                let want = it.next().unwrap_or("?").to_string();
                let side = it.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(35.0).to_radians();
                if want == "?" {
                    info!("PHOTO landmarks: {}", self.marks.0.iter().map(|m| m.name).collect::<Vec<_>>().join(" "));
                }
                let m = self.marks.0.iter().find(|m| m.name.starts_with(&want))?;
                self.close_up(m.dir, m.size, m.size * 1.7 + 3.0, phase(m.dir, 0.6), side, m.size > 1.2)
            }
            other => {
                // the nearest one to the crash site, by day unless told otherwise
                let (_, dir, tall) = self
                    .things
                    .iter()
                    .filter(|t| t.0 == other)
                    .max_by(|a, b| a.1.y.total_cmp(&b.1.y))
                    .copied()?;
                self.close_up(dir, tall, tall * 1.3 + 2.4, phase(dir, 0.6), num(30.0).to_radians(), arg == Some("near"))
            }
        })
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn take_photos(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut roll: ResMut<PhotoRoll>,
    planet: Res<CurrentPlanet>,
    marks: Res<crate::planet::Landmarks>,
    mut run: ResMut<RunState>,
    mut hero: Query<(&mut Player, &mut Visibility), (With<LocalPlayer>, Without<Node>)>,
    mut cam: Query<(&mut Transform, &mut Projection), With<PlayerRig>>,
    things: Query<(&Transform, Option<&crate::interact::Interactable>, Option<&crate::interact::Pot>, Has<crate::interact::ChargeShrine>, Has<crate::bestiary::MimicDisguise>), Without<PlayerRig>>,
    meshes: Query<&ViewVisibility, With<Mesh3d>>,
    capturing: Query<(), With<Screenshot>>,
    (flora, lines, curtain): (Option<Res<crate::gimmicks::WorldFlora>>, Option<Res<crate::techs::GrindLines>>, Res<crate::curtain::Curtain>),
    mut exit: MessageWriter<AppExit>,
) {
    if !curtain.is_gone() {
        return;
    }
    let dt = time.delta_secs();
    roll.waited += dt;
    if roll.at >= roll.shots.len() {
        // the last picture is still on its way back from the GPU
        if capturing.is_empty() && roll.waited > 1.5 {
            info!("PHOTO done");
            exit.write(AppExit::Success);
        }
        return;
    }
    let shot = roll.shots[roll.at].clone();
    if roll.frame == 0 {
        if !capturing.is_empty() {
            return;
        }
        use crate::interact::InteractKind as K;
        let standing = things
            .iter()
            .filter_map(|(tf, it, pot, charge, mimic)| {
                let what = match (it, pot) {
                    (Some(it), _) => match it.kind {
                        K::Chest if mimic => ("mimic", 1.5),
                        K::Chest => ("chest", 1.5),
                        K::ShadyGuy => ("shady", 2.2),
                        K::GreedShrine => ("greed", 2.4),
                        K::MagnetShrine => ("magnet", 2.4),
                        K::Moai => ("moai", 2.8),
                        K::Microwave => ("microwave", 1.8),
                        K::Cage => ("cage", 2.2),
                        K::Teleporter => ("teleporter", 3.5),
                        K::RewardChest => ("cache", 1.5),
                        K::Bell => ("door", 3.5),
                        K::Hoard => ("hoard", 2.0),
                        K::Camp(place) => match place {
                            crate::camp::Place::Hatch => ("hatch", 3.2),
                            crate::camp::Place::Shelf => ("shelf", 2.4),
                            crate::camp::Place::Set => ("set", 2.6),
                            crate::camp::Place::Mast => ("mast", 4.6),
                            crate::camp::Place::Line => ("line", 2.8),
                        },
                    },
                    (None, Some(p)) => (if p.silver { "silver" } else { "pot" }, 1.1),
                    _ if charge => ("charge", 2.6),
                    _ => return None,
                };
                Some((what.0, tf.translation.normalize_or(Vec3::Y), what.1))
            })
            .chain(flora.iter().flat_map(|f| &f.plants).map(|p| ("plant", p.dir, 1.6)))
            .chain(lines.iter().flat_map(|l| &l.spines).map(|s| ("rail", s.pts[0], 1.0)))
            .collect();
        let scene = Scene { planet: &planet, run: &run, marks: &marks, things: standing };
        roll.pose = scene.pose(&shot);
        if roll.pose.is_none() {
            warn!("PHOTO {shot}: nothing here answers to that");
            roll.at += 1;
            return;
        }
    }
    let Some(pose) = roll.pose else { return };
    run.sun_phase = pose.sun_phase;
    if let Ok((mut p, mut vis)) = hero.single_mut() {
        if let Some((dir, facing)) = pose.hero {
            p.dir = dir;
            p.facing = (facing - dir * facing.dot(dir)).normalize_or(sphere::tangent_frame(dir).0);
            p.vel_t = Vec3::ZERO;
            p.vel_r = 0.0;
            p.height = 0.0;
        } else {
            // out of the picture, but the sky still reads its day and night from them
            p.dir = pose.eye.normalize_or(Vec3::Y);
        }
        *vis = if pose.hero.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let Ok((mut tf, mut proj)) = cam.single_mut() {
        *tf = Transform::from_translation(pose.eye).looking_at(pose.look, pose.up);
        if let Projection::Perspective(pp) = &mut *proj {
            pp.fov = pose.fov_deg.to_radians();
        }
    }
    let (hold, timed) = roll.frames;
    let settle = match roll.at {
        0 => hold + (roll.warmup * 4.0) as u32,
        // (the same place again has settled already)
        n if roll.clock && roll.shots[n - 1] == shot => 1,
        _ => hold,
    };
    if roll.at == 0 && roll.waited < roll.warmup {
        roll.frame = roll.frame.clamp(1, hold);
        return;
    }
    roll.frame += 1;
    if roll.frame == settle {
        roll.wall = 0.0;
        roll.cpu0 = cpu_seconds();
    } else if roll.frame > settle {
        roll.wall += dt;
    }
    if roll.frame >= settle + timed {
        let n = timed as f32;
        let (seen, all) = (meshes.iter().filter(|v| v.get()).count(), meshes.iter().count());
        info!(
            "PHOTO {shot} wall_ms={:.0} cpu_ms={:.0} meshes={seen}/{all}",
            roll.wall / n * 1000.0,
            (cpu_seconds() - roll.cpu0) / n as f64 * 1000.0,
        );
        if !roll.clock {
            let file = format!("{}-{:02}-{}.png", roll.out, roll.at + 1, shot.replace([':', '@', '/', '.'], "_"));
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        }
        roll.at += 1;
        roll.frame = 0;
        roll.waited = 0.0;
    }
}
