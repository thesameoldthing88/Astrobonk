//! The gallery (`--dev --gallery SHEETS [--photo-out PREFIX]`): contact sheets of what we
//! model, side by side under the game's own light, ink and lens, so shapes, poses and faces
//! can be judged by eye instead of caught in passing in a bot run.
//!
//! SHEETS is comma-separated:
//!
//! | sheet | what is on it |
//! |---|---|
//! | `suits` `suits-back` `suits-side` | the twelve suits from the front / the back / three-quarter |
//! | `locked` | the twelve as the wardrobe shows them before they are earned |
//! | `run` `sprint` `jog` | eight frames of the run cycle from the side at three speeds |
//! | `chase` | the poses of a run as the chase camera sees them |
//! | `poses` | the same poses from the front quarter |
//! | `faces` | every face, close |
//! | `arms` `arms-back` | every weapon in a hand |
//! | `models` | every weapon on its own |
//! | `film:NAME` | eight frames of one weapon being used (`film:Wrench`) |
//! | `hero` | one Milo, large, from three sides |
//! | `gear:SUIT` `gear-side:SUIT` `gear-run:SUIT` | what he has brought back, scuffed, polished and gold, from both sides |
//! | `map` | the map on his shell, one world after the other |
//! | `horde` `horde-…` | every enemy and boss: see `horde/sheets.rs` |
//!
//! Dev-only, menus only, presentation only: not registered in `headless.rs`.

use crate::armory;
use crate::content::characters::SuitKind;
use crate::content::weapons::WeaponKind;
use crate::milo::{self, Drive, Face, Puppet, Stance, Still};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use std::f32::consts::PI;

/// Far from anything a menu draws.
pub(crate) const STAGE: Vec3 = Vec3::new(0.0, 600.0, 0.0);
/// Frames a sheet stands before it is taken (springs and eases have to come to rest), and the
/// first one also waits out pipeline compilation.
const SETTLE_FRAMES: u32 = 14;
const WARMUP_SECS: f32 = 6.0;

pub struct GalleryPlugin;

impl Plugin for GalleryPlugin {
    fn build(&self, app: &mut App) {
        if !crate::dev_flag("--gallery") {
            return;
        }
        app.insert_resource(Roll::from_args())
            .add_systems(Startup, light_stage)
            .add_systems(PostUpdate, take_sheets.before(TransformSystems::Propagate).before(bevy::camera::CameraUpdateSystems));
    }
}

#[derive(Resource)]
struct Roll {
    sheets: Vec<String>,
    out: String,
    at: usize,
    frame: u32,
    waited: f32,
    /// Leaving: frames since the last sheet, so its file gets written.
    done: u32,
}

impl Roll {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let arg = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
        let sheets = arg("--gallery").unwrap_or_else(|| "suits".into()).split(',').map(String::from).collect();
        let out = arg("--photo-out").unwrap_or_else(|| format!("{}/gallery", std::env::var("APPDATA").unwrap_or_else(|_| ".".into())));
        Self { sheets, out, at: 0, frame: 0, waited: 0.0, done: 0 }
    }
}

#[derive(Component)]
pub(crate) struct OnSheet;

/// How the camera stands to a sheet: the point it looks at, how far round and how high it is,
/// how much of the world is across the frame, and its field of view.
pub(crate) struct Lens {
    pub aim: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub width: f32,
    pub fov: f32,
}

/// Daylight on the Moon.
fn light_stage(mut commands: Commands, mut ambient: ResMut<GlobalAmbientLight>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let day = crate::content::planets::PlanetKind::Moon.def().light;
    ambient.brightness = day.ambient_day;
    ambient.color = day.ambient_day_color;
    commands.spawn((
        crate::daynight::SunLight,
        DirectionalLight { illuminance: day.sun_lux, shadows_enabled: true, ..default() },
        bevy::light::CascadeShadowConfigBuilder { maximum_distance: 90.0, first_cascade_far_bound: 30.0, num_cascades: 2, ..default() }.build(),
        Transform::from_translation(Vec3::new(-0.55, 0.85, 0.50)).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(400.0, 1.0, 400.0))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.46, 0.47, 0.55), perceptual_roughness: 1.0, reflectance: 0.0, ..default() })),
        Transform::from_translation(STAGE + Vec3::Y * (milo::GROUND - 0.5)),
    ));
}

#[allow(clippy::type_complexity)]
fn take_sheets(
    mut commands: Commands,
    time: Res<Time>,
    mut roll: ResMut<Roll>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lens: Local<Option<Lens>>,
    mut cams: Query<(&mut Transform, &mut Projection), With<crate::player::PlayerRig>>,
    mut roots: Query<&mut Visibility, (With<Node>, Without<ChildOf>, Without<crate::picture::Frame>)>,
    old: Query<Entity, With<OnSheet>>,
    mut exit: MessageWriter<AppExit>,
) {
    for mut v in &mut roots {
        if *v != Visibility::Hidden {
            *v = Visibility::Hidden;
        }
    }
    let Some(name) = roll.sheets.get(roll.at).cloned() else {
        roll.done += 1;
        if roll.done > 12 {
            exit.write(AppExit::Success);
        }
        return;
    };
    if roll.frame == 0 {
        for e in &old {
            commands.entity(e).despawn();
        }
        *lens = Some(hang(&name, &mut commands, &mut meshes, &mut materials));
    }
    if let Some(l) = &*lens {
        for (mut tf, mut proj) in &mut cams {
            let dist = l.width * 0.5 / (l.fov.to_radians() * 0.5).tan() * 9.0 / 16.0;
            let dir = Quat::from_rotation_y(l.yaw) * Quat::from_rotation_x(-l.pitch) * Vec3::Z;
            *tf = Transform::from_translation(l.aim + dir * dist).looking_at(l.aim, Vec3::Y);
            if let Projection::Perspective(p) = &mut *proj {
                p.fov = l.fov.to_radians();
            }
        }
    }
    roll.frame += 1;
    roll.waited += time.delta_secs();
    let warm = if roll.at == 0 { WARMUP_SECS } else { 0.0 };
    if roll.frame < SETTLE_FRAMES || roll.waited < warm {
        return;
    }
    let file = format!("{}-{:02}-{}.png", roll.out, roll.at + 1, name.replace([':', '/', '.', ' '], "_"));
    info!("GALLERY {name} -> {file}");
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
    roll.at += 1;
    roll.frame = 0;
    roll.waited = 0.0;
}

/// The moments of a run worth looking at.
fn moments() -> Vec<(&'static str, Drive, Still)> {
    let run = crate::config::PLAYER_RUN_SPEED;
    let foot = |k: f32| Drive { vel: Vec2::new(0.0, run * k), ..default() };
    let air = |vel_r: f32, height: f32| Drive { vel: Vec2::new(0.0, run), vel_r, height, grounded: false, ..default() };
    let on = |stance: Stance, k: f32| Drive { stance, ..foot(k) };
    let still = Still::default();
    vec![
        ("stand", foot(0.0), Still { phase: Some(0.1), ..still }),
        ("run", foot(1.0), Still { phase: Some(0.10), ..still }),
        ("run2", foot(1.0), Still { phase: Some(0.42), ..still }),
        ("sprint", foot(1.9), Still { phase: Some(0.30), ..still }),
        ("rise", air(7.0, 0.8), Still { phase: Some(0.2), ..still }),
        ("fall", air(-7.0, 2.0), Still { phase: Some(0.2), ..still }),
        ("flip", air(5.0, 1.6), Still { flip: Some(0.12), ..still }),
        ("slide", on(Stance::Slide, 1.6), still),
        ("grind", on(Stance::Grind, 1.8), still),
        ("slam", Drive { grounded: false, vel_r: -20.0, height: 1.2, ..on(Stance::Slam, 0.3) }, still),
        ("hover", Drive { grounded: false, height: 0.6, ..on(Stance::Hover, 0.2) }, still),
        ("landing", foot(0.0), Still { crouch: Some(0.9), ..still }),
        ("down", on(Stance::Down, 0.0), still),
        ("scared", Drive { fear: 1.0, ..foot(0.0) }, Still { phase: Some(0.1), ..still }),
    ]
}

/// Put a sheet's exhibits on the stage and say how to look at them.
fn hang(name: &str, commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Lens {
    if name.starts_with("horde") {
        return crate::horde::sheets::hang(name, commands);
    }
    let (kind, arg) = name.split_once(':').unwrap_or((name, ""));
    // exhibits stand in rows, first row at the back; `turn` 0 faces the camera
    let mut puppet = |look, pup: Puppet, x: f32, z: f32, turn: f32| {
        let at = STAGE + Vec3::new(x, pup.drive.height, z);
        let e = commands
            .spawn((OnSheet, pup, Transform::from_translation(at).with_rotation(Quat::from_rotation_y(PI + turn)), Visibility::default()))
            .id();
        milo::build(commands, e, meshes, materials, look, milo::Beam::Off);
    };
    let buzz = SuitKind::Buzz.look();
    let grid = |i: usize, cols: usize, dx: f32, dz: f32, n: usize| {
        let (c, r) = (i % cols, i / cols);
        let rows = n.div_ceil(cols);
        ((c as f32 - (cols as f32 - 1.0) * 0.5) * dx, (r as f32 - (rows as f32 - 1.0) * 0.5) * dz)
    };
    let sheet = |width: f32, pitch: f32| Lens { aim: STAGE + Vec3::Y * 0.05, yaw: 0.0, pitch, width, fov: 24.0 };
    match kind {
        "suits" | "suits-back" | "suits-side" | "locked" => {
            let turn = match kind {
                "suits-back" => PI,
                "suits-side" => PI * 0.80,
                _ => 0.0,
            };
            for (i, s) in SuitKind::ALL.into_iter().enumerate() {
                let (x, z) = grid(i, 6, 1.85, 3.4, 12);
                let look = if kind == "locked" { s.look().silhouette() } else { s.look() };
                let arms = if kind == "locked" { vec![] } else { vec![s.def().weapon] };
                puppet(look, Puppet { arms, still: Some(Still { phase: Some(0.1), ..default() }), ..default() }, x, z, turn);
            }
            sheet(12.4, 0.42)
        }
        // what he has brought back: as it came off, polished, gold; from the front and from behind,
        // on whoever is asked for (`gear:ironclad`, `gear-side:b0nk`, `gear-run:buzz`)
        "gear" | "gear-side" | "gear-run" => {
            use crate::worn::{Parts, Shine, Worn};
            let suit = SuitKind::from_name(arg).unwrap_or(SuitKind::Buzz);
            let all = |s: Shine| crate::content::journey::fights().fold(Parts::default(), |p, (_, f)| p.with(f.part, s));
            let runs = kind == "gear-run";
            for i in 0..6 {
                let s = [Shine::Scuffed, Shine::Clean, Shine::Gold][i % 3];
                let drive = Drive { vel: Vec2::new(0.0, if runs { crate::config::PLAYER_RUN_SPEED } else { 0.0 }), ..default() };
                let still = Still { phase: Some(if runs { 0.10 + 0.3 * (i % 3) as f32 } else { 0.1 }), ..default() };
                let turn = if i < 3 { 0.0 } else { PI } + if kind == "gear-side" { PI * 0.30 } else { 0.0 };
                puppet(suit.look_in(Worn { parts: all(s), ..default() }), Puppet { drive, arms: vec![suit.def().weapon], still: Some(still), ..default() }, (i as f32 - 2.5) * 1.42, 0.0, turn);
            }
            Lens { aim: STAGE + Vec3::Y * 0.22, ..sheet(8.7, 0.24) }
        }
        // the map on his back, one world after the other, and what is in the middle of it at the end
        "map" => {
            let mut c = crate::save::Counters::default();
            for (i, world) in crate::content::journey::STOPS.iter().map(|s| s.world).take(6).enumerate() {
                c.beaten.insert(world, 1);
                c.doors.insert(world, 1);
                let worn = crate::worn::Worn { parts: crate::worn::Parts::earned(&c), ..default() };
                let (x, z) = grid(i, 3, 1.7, 2.6, 6);
                let suit = [SuitKind::Buzz, SuitKind::Yuki, SuitKind::Nova][i % 3];
                puppet(suit.look_in(worn), Puppet { still: Some(Still { phase: Some(0.1), ..default() }), ..default() }, x, z, PI);
            }
            sheet(5.6, 0.55)
        }
        "run" | "sprint" | "jog" => {
            let k = match kind {
                "sprint" => 1.9,
                "jog" => 0.5,
                _ => 1.0,
            };
            for i in 0..8 {
                let drive = Drive { vel: Vec2::new(0.0, crate::config::PLAYER_RUN_SPEED * k), ..default() };
                let still = Still { phase: Some(i as f32 / 8.0), ..default() };
                let (x, z) = grid(i, 4, 2.0, 3.0, 8);
                puppet(buzz, Puppet { drive, still: Some(still), arms: vec![WeaponKind::Wrench], ..default() }, x, z, -PI * 0.5);
            }
            sheet(9.0, 0.16)
        }
        "chase" | "poses" => {
            let all = moments();
            let n = all.len();
            for (i, (_, drive, still)) in all.into_iter().enumerate() {
                let (x, z) = grid(i, 5, 2.5, 3.6, n);
                puppet(buzz, Puppet { drive, still: Some(still), arms: vec![WeaponKind::Wrench], ..default() }, x, z, if kind == "chase" { PI } else { 0.45 });
            }
            Lens { aim: STAGE + Vec3::new(0.0, 0.2, 0.3), ..sheet(14.6, 0.46) }
        }
        "faces" => {
            for (i, f) in Face::ALL.into_iter().enumerate() {
                let (x, _) = grid(i, 7, 1.15, 0.0, 7);
                puppet(buzz, Puppet { face: Some(f), still: Some(Still { phase: Some(0.1), ..default() }), ..default() }, x, 0.0, 0.0);
            }
            Lens { aim: STAGE + Vec3::Y * 0.2, ..sheet(8.2, 0.05) }
        }
        "arms" | "arms-back" => {
            let turn = if kind == "arms" { 0.35 } else { PI * 0.88 };
            for (i, w) in WeaponKind::BASE.into_iter().enumerate() {
                let (x, z) = grid(i, 8, 1.75, 2.9, WeaponKind::BASE.len());
                let still = Still { phase: Some(0.1), ..default() };
                puppet(buzz, Puppet { arms: vec![w], still: Some(still), ..default() }, x, z, turn);
            }
            sheet(15.4, 0.60)
        }
        "models" => {
            let (paint, glow) = (milo::paint(materials), milo::glow(materials));
            for (i, w) in WeaponKind::BASE.into_iter().enumerate() {
                let (x, z) = grid(i, 8, 1.15, 1.2, WeaponKind::BASE.len());
                let m = armory::model(w);
                let q = match armory::grip(w) {
                    armory::Grip::Swing | armory::Grip::Raise => Quat::from_rotation_y(0.5),
                    armory::Grip::Throw => Quat::from_rotation_x(1.1),
                    _ => Quat::from_rotation_y(-PI * 0.5 - 0.35),
                };
                let tf = Transform::from_translation(STAGE + Vec3::new(x, -0.35, z)).with_rotation(q);
                commands.spawn((OnSheet, Mesh3d(meshes.add(m.solid.build())), MeshMaterial3d(paint.clone()), tf));
                commands.spawn((OnSheet, Mesh3d(meshes.add(m.glow.build())), MeshMaterial3d(glow.clone()), tf));
            }
            sheet(9.6, 0.62)
        }
        "film" => {
            let want = arg.to_lowercase();
            let w = WeaponKind::BASE.into_iter().find(|w| format!("{w:?}").to_lowercase().starts_with(&want)).unwrap_or(WeaponKind::Wrench);
            let every = w.def().cooldown.clamp(0.3, 1.2);
            for i in 0..8 {
                // first row the stroke itself, second row what is between strokes
                let age = if i < 5 { i as f32 * 0.05 } else { every - (7 - i) as f32 * 0.07 - 0.01 };
                let still = Still { phase: Some(0.1), shot: Some((age, 1 + usize::from(i >= 5) as u32, every)), ..default() };
                let (x, z) = grid(i, 4, 2.2, 3.0, 8);
                puppet(buzz, Puppet { arms: vec![w], still: Some(still), ..default() }, x, z, PI);
            }
            sheet(9.4, 0.42)
        }
        _ => {
            for (i, turn) in [0.35, PI * 0.5 + 0.2, PI - 0.25].into_iter().enumerate() {
                let (x, _) = grid(i, 3, 1.7, 0.0, 3);
                let suit = SuitKind::ALL.into_iter().find(|s| format!("{s:?}").to_lowercase().starts_with(&arg.to_lowercase())).unwrap_or(SuitKind::Buzz);
                puppet(suit.look(), Puppet { arms: vec![suit.def().weapon], still: Some(Still { phase: Some(0.1), ..default() }), ..default() }, x, 0.0, turn);
            }
            sheet(5.2, 0.22)
        }
    }
}
