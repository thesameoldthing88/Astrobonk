//! THE CABIN: the inside of his ship, the half of it that is left. It is where the suits hang
//! (`suits::Mannequin` tries them on, `ui/wardrobe.rs` lays them out), and he has made it nice.
//!
//! Built **as seen**: x to the right, y up, z toward whoever is looking, his boots at the origin's
//! foot. The wall is a cone of quilted panels with its near half cut away, and the camera stands
//! where that half was. He is a third of the way across; the far side of the wall is left plain,
//! because the page hangs there.
//!
//! It has the window to itself: this camera draws the whole screen while the wardrobe is open
//! (`crate::title` stands down for it).
//!
//! Presentation only: not registered in `headless.rs`.

use crate::config;
use crate::meshkit::{at, tone, MeshData};
use crate::milo::GROUND;
use crate::player::PlayerRig;
use crate::scenery::kit::{put, turn_x, turn_y, turn_z, turtle_badge, v3, Dice};
use crate::sets::{lumens, OnSet, OwnLook, CABIN};
use crate::suits::{Mannequin, WardrobeScene, STAGE};
use crate::ui::kit::Feel;
use crate::AppState;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::{Bloom, BloomPrefilter};
use bevy::prelude::*;
use bevy::render::view::Hdr;
use std::f32::consts::PI;

pub struct CabinPlugin;

impl Plugin for CabinPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cabin>()
            .add_systems(OnEnter(AppState::CharSelect), stand_down)
            .add_systems(Update, (swing, watch).run_if(any_with_component::<WardrobeScene>));
    }
}

/// The game's own camera has nothing to look at here. (The title keeps it off while it is up; but
/// a joiner comes in from the page that says how it went, and that page has it on: he paid for a
/// second picture nobody could see.) Whatever wants it next switches it on, `title::strike`.
fn stand_down(mut rig: Query<&mut Camera, With<PlayerRig>>) {
    for mut c in &mut rig {
        c.is_active = false;
    }
}

/// What it is made of, made once.
#[derive(Resource)]
pub struct Cabin {
    room: Handle<Mesh>,
    lights: Handle<Mesh>,
    lamp: [Handle<Mesh>; 2],
    paint: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
}

impl FromWorld for Cabin {
    fn from_world(world: &mut World) -> Self {
        let mut s = Set::default();
        wall(&mut s.paint);
        floor(&mut s.paint);
        porthole(&mut s);
        crack(&mut s);
        shelf(&mut s);
        luggage(&mut s.paint);
        fairy_lights(&mut s);
        let lamp = lamp();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut add = |m: MeshData| meshes.add(crate::scenery::mesh(m));
        let (room, lights, lamp) = (add(s.paint), add(s.glow), [add(lamp.paint), add(lamp.glow)]);
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        Self { room, lights, lamp, paint: crate::milo::paint(&mut materials), glow: crate::milo::glow(&mut materials) }
    }
}

#[derive(Default)]
struct Set {
    paint: MeshData,
    glow: MeshData,
}

// ------------------------------------------------------------------ the room

const CREAM: Color = Color::srgb(0.96, 0.90, 0.74);
const BRASS: Color = Color::srgb(0.93, 0.70, 0.30);
const NIGHT: Color = Color::srgb(0.10, 0.10, 0.22);
const MINT: Color = Color::srgb(0.36, 0.80, 0.69);
const PINK: Color = Color::srgb(1.0, 0.56, 0.72);

/// How far out the wall is at a height above the floor.
fn round(h: f32) -> f32 {
    2.62 + 0.30 * (h / 0.9).min(1.0) - 0.62 * ((h - 1.1).max(0.0) / 1.4).powf(1.35)
}

/// A place on it: so many degrees round from straight behind him, to the right, and so high,
/// standing `out` from it into the room, and turned to face the middle.
fn on_wall(deg: f32, h: f32, out: f32) -> Transform {
    let a = deg.to_radians();
    let r = round(h) - out;
    put(a.sin() * r, GROUND + h, -a.cos() * r, Quat::from_rotation_y(-a) * turn_x(-6.0 - 26.0 * ((h - 1.1).max(0.0) / 1.4).min(1.0)))
}

/// Panels across, and up.
const PANEL: (f32, f32) = (15.0, 0.62);

/// Quilted, so that it does not hurt when it stops suddenly.
fn wall(m: &mut MeshData) {
    let (across, up) = (240.0, 3.3);
    let k = m.mark();
    m.add_patch(
        128,
        84,
        |u, v| {
            let (deg, h) = ((u - 0.5) * across, v * up);
            let seam = |x: f32| (x.fract().min(1.0 - x.fract()) * 2.0).clamp(0.0, 1.0);
            let (x, y) = (seam(deg / PANEL.0 + 100.5), seam(h / PANEL.1 + 0.28));
            // a cushion: round to its edges, a dimple where the button is
            let puff = (1.0 - (1.0 - x).powi(4)) * (1.0 - (1.0 - y).powi(4));
            let r = round(h) - 0.105 * puff;
            let a = deg.to_radians();
            Vec3::new(a.sin() * r, GROUND + h, -a.cos() * r)
        },
        Transform::IDENTITY,
        Color::WHITE,
    );
    let (band, main) = (v3(Color::srgb(0.30, 0.55, 0.62)), v3(Color::srgb(0.47, 0.47, 0.72)));
    m.paint_since(k, move |p, _, _| {
        let h = p.y - GROUND;
        let deg = p.x.atan2(-p.z).to_degrees();
        let seam = |x: f32| (x.fract().min(1.0 - x.fract()) * 2.0).clamp(0.0, 1.0);
        let edge = seam(deg / PANEL.0 + 100.5).min(seam(h / PANEL.1 + 0.28) * 1.4);
        let c = if h < PANEL.1 * 0.72 { band } else { main };
        // every other cushion a shade lighter: it was mended with what there was
        let odd = ((deg / PANEL.0 + 100.5).floor() as i32 + (h / PANEL.1 + 0.28).floor() as i32).rem_euclid(2);
        c * (if odd == 0 { 1.0 } else { 0.88 }) * (0.42 + 0.58 * (edge / 0.16).min(1.0))
    });
    // a rail at hip height, and four ribs that held it all together
    let rail: Vec<Vec3> = (0..=48).map(|i| on_wall(-118.0 + 236.0 * i as f32 / 48.0, PANEL.1 * 0.72, 0.03).translation).collect();
    m.add_tube(&rail, &vec![0.045; rail.len()], 10, Transform::IDENTITY, CREAM);
    for deg in [-82.5f32, -37.5, 37.5, 82.5] {
        let path: Vec<Vec3> = (0..=22).map(|i| on_wall(deg, up * i as f32 / 22.0, 0.02).translation).collect();
        m.add_tube(&path, &vec![0.080; path.len()], 10, Transform::IDENTITY, tone(CREAM, 0.94));
        for i in 0..8 {
            let tf = on_wall(deg, 0.30 + i as f32 * 0.40, 0.095);
            m.add_ball(Vec3::new(0.026, 0.026, 0.018), 10, 6, tf, tone(CREAM, 0.62));
        }
    }
}

fn floor(m: &mut MeshData) {
    let g = GROUND;
    // plates, bolted down, with whatever has been spilt in the gaps
    let k = m.mark();
    let (wide, deep) = (6.4, 5.6);
    m.add_patch(104, 92, |u, v| Vec3::new((u - 0.5) * wide, g - 0.012, 0.6 - (v - 0.5) * deep), Transform::IDENTITY, Color::WHITE);
    let (a, b) = (v3(Color::srgb(0.40, 0.43, 0.62)), v3(Color::srgb(0.35, 0.38, 0.57)));
    m.paint_since(k, move |p, _, _| {
        const PLATE: f32 = 0.78;
        // (they are laid like bricks: every other row starts half a plate on)
        let z = p.z / PLATE + 40.3;
        let x = p.x / PLATE + 40.5 + 0.5 * (z.floor() as i32 % 2) as f32;
        let seam = |x: f32| (x.fract().min(1.0 - x.fract()) * PLATE / 0.055).min(1.0);
        let c = if (x.floor() as i32 * 7 + z.floor() as i32 * 3) % 5 < 2 { a } else { b };
        c * (0.45 + 0.55 * seam(x).min(seam(z)))
    });
    // a rug somebody made, out of rope
    let bands = [(1.06f32, PINK), (0.94, CREAM), (0.80, MINT), (0.64, CREAM), (0.50, BRASS), (0.36, CREAM), (0.20, MINT)];
    for (i, (r, c)) in bands.into_iter().enumerate() {
        m.add_lathe(&[(r, 0.0), (r, 0.014), (r - 0.03, 0.026), (0.0, 0.026 + 0.0006 * i as f32)], 60, at(Vec3::new(0.0, g - 0.012 + 0.0008 * i as f32, 0.0)), tone(c, 0.90));
    }
    for i in 0..34 {
        let q = Quat::from_rotation_y(i as f32 / 34.0 * PI * 2.0);
        m.add_tube(&[q * Vec3::new(0.0, g + 0.004, 1.04), q * Vec3::new(0.0, g - 0.004, 1.16)], &[0.013, 0.009], 5, Transform::IDENTITY, CREAM);
    }
}

/// The one with the view.
fn porthole(s: &mut Set) {
    let tf = on_wall(12.5, 1.98, 0.085);
    let m = &mut s.paint;
    m.add_torus(0.56, 0.085, 44, 12, tf * at(Vec3::ZERO).with_rotation(turn_x(90.0)), BRASS);
    m.add_torus(0.47, 0.040, 44, 8, tf * at(Vec3::Z * 0.02).with_rotation(turn_x(90.0)), tone(BRASS, 0.62));
    for i in 0..8 {
        let q = Quat::from_rotation_z(i as f32 / 8.0 * PI * 2.0 + 0.39);
        m.add_ball(Vec3::new(0.032, 0.032, 0.024), 10, 6, tf * at(q * Vec3::Y * 0.56 + Vec3::Z * 0.075), tone(BRASS, 1.14));
    }
    let g = &mut s.glow;
    let k = g.mark();
    let pane = tf * at(Vec3::Z * 0.004).with_rotation(turn_x(90.0));
    g.add_cylinder(0.49, 0.012, 40, pane, Color::WHITE);
    let (low, high) = (Vec3::new(0.030, 0.070, 0.190), Vec3::new(0.008, 0.016, 0.060));
    g.paint_since(k, move |p, _, _| low.lerp(high, ((p.y - tf.translation.y) / 0.98 + 0.5).clamp(0.0, 1.0)));
    let mut d = Dice::new(29);
    let home = Vec2::new(-0.15, -0.02);
    for i in 0..30 {
        let p = Vec2::from_angle(d.range(0.0, 6.28)) * 0.46 * d.unit().sqrt();
        if p.distance(home) > 0.19 {
            g.add_ball(Vec3::splat(if i % 5 == 0 { 0.011 } else { d.range(0.0045, 0.008) }), 6, 4, tf * at(p.extend(0.016)), Color::linear_rgb(0.95, 1.0, 1.1));
        }
    }
    // and there it is
    let flat = |r: f32| Vec3::new(r, r, 0.006);
    for (r, k) in [(0.155, 0.05), (0.135, 0.10), (0.118, 0.20)] {
        g.add_ball(flat(r), 26, 6, tf * at(home.extend(0.016 + (0.16 - r) * 0.05)), Color::linear_rgb(0.05 + 0.25 * k, 0.16 + 1.1 * k, 0.32 + 1.5 * k));
    }
    let round = tf * at(home.extend(0.026));
    g.add_ball(flat(0.100), 28, 6, round, Color::linear_rgb(0.12, 0.62, 1.25));
    for (x, y, rx, ry, a) in [(-0.030, 0.030, 0.044, 0.026, 24.0f32), (0.040, -0.012, 0.030, 0.040, -12.0), (-0.022, -0.050, 0.026, 0.018, 8.0)] {
        g.add_ball(Vec3::new(rx, ry, 0.005), 16, 4, round * put(x, y, 0.005, turn_z(a)), Color::linear_rgb(0.18, 0.92, 0.42));
    }
    g.add_ball(Vec3::new(0.052, 0.010, 0.004), 14, 4, round * put(0.012, 0.062, 0.010, turn_z(-8.0)), Color::linear_rgb(1.3, 1.4, 1.5));
}

/// Where it came apart, and what he did about it.
fn crack(s: &mut Set) {
    let tf = on_wall(-27.0, 2.30, 0.112);
    let pts = [(-0.52, 0.16), (-0.30, 0.07), (-0.20, 0.15), (0.02, 0.02), (0.14, 0.09), (0.44, -0.12)].map(Vec2::from);
    let mut ring: Vec<Vec2> = pts.iter().enumerate().map(|(i, p)| *p + Vec2::Y * [0.0, 0.028, 0.040, 0.050, 0.034, 0.0][i]).collect();
    ring.extend(pts.iter().enumerate().rev().skip(1).take(4).map(|(i, p)| *p - Vec2::Y * [0.0, 0.030, 0.042, 0.046, 0.032, 0.0][i]));
    ring.reverse();
    s.paint.add_extrude(&ring, 0.014, 0.0, tf, NIGHT);
    for (x, y) in [(-0.24, 0.10), (0.04, 0.05), (0.17, 0.06)] {
        s.glow.add_ball(Vec3::splat(0.010), 6, 4, tf * at(Vec3::new(x, y, 0.012)), Color::linear_rgb(0.9, 1.0, 1.2));
    }
    for (x, y, long, deg, c) in [(-0.33, 0.12, 0.21, 74.0, BRASS), (0.27, -0.02, 0.24, 62.0, CREAM), (-0.07, 0.07, 0.19, 106.0, PINK)] {
        s.paint.add_box(Vec3::new(long * 2.0, 0.105, 0.012), tf * put(x, y, 0.024, turn_z(deg)), c);
    }
}

/// What he looks at while he is getting dressed.
fn shelf(s: &mut Set) {
    let tf = on_wall(-31.0, 1.36, 0.30);
    let m = &mut s.paint;
    m.add_pillow(Vec3::new(0.66, 0.032, 0.19), 7.0, 3, tf, Color::srgb(0.68, 0.44, 0.29));
    for x in [-0.46f32, 0.46] {
        m.add_tube(&[Vec3::new(x, -0.02, 0.12), Vec3::new(x, -0.24, -0.17)], &[0.020, 0.020], 6, tf, BRASS);
    }
    // something green, in a mug
    let mug = tf * at(Vec3::new(-0.40, 0.03, 0.02));
    m.add_lathe(&[(0.0, 0.0), (0.085, 0.0), (0.10, 0.02), (0.10, 0.17), (0.085, 0.17), (0.08, 0.145), (0.0, 0.145)], 18, mug, PINK);
    m.add_squircle(Vec3::new(0.068, 0.115, 0.068), 2.4, 3, mug * at(Vec3::Y * 0.24), Color::srgb(0.30, 0.66, 0.40));
    m.add_ball(Vec3::new(0.038, 0.050, 0.038), 10, 7, mug * at(Vec3::new(0.070, 0.29, 0.0)), Color::srgb(0.36, 0.74, 0.44));
    m.add_ball(Vec3::splat(0.026), 10, 7, mug * at(Vec3::new(0.0, 0.36, 0.0)), Color::srgb(1.0, 0.78, 0.86));
    // a jar of pencils
    let jar = tf * at(Vec3::new(-0.16, 0.03, 0.03));
    m.add_lathe(&[(0.0, 0.0), (0.062, 0.0), (0.066, 0.01), (0.066, 0.13), (0.056, 0.13), (0.056, 0.11), (0.0, 0.11)], 16, jar, MINT);
    for (x, z, lean, c) in [(-0.02, 0.01, 10.0f32, BRASS), (0.022, 0.0, -9.0, PINK), (0.0, -0.02, 2.0, Color::srgb(0.42, 0.66, 0.96))] {
        m.add_tube(&[Vec3::Y * 0.08, Vec3::Y * 0.26], &[0.011, 0.011], 6, jar * put(x, 0.0, z, turn_z(lean)), c);
        m.add_cone(0.011, 0.03, 6, jar * put(x, 0.0, z, turn_z(lean)) * at(Vec3::Y * 0.275), CREAM);
    }
    // the picture. He drew it himself
    let frame = tf * put(0.22, 0.245, -0.055, turn_z(4.0) * turn_x(-9.0));
    m.add_box(Vec3::new(0.40, 0.46, 0.022), frame, CREAM);
    m.add_box(Vec3::new(0.33, 0.33, 0.012), frame * at(Vec3::new(0.0, 0.035, 0.012)), Color::srgb(0.60, 0.84, 0.98));
    turtle_badge(m, 0.155, frame * put(0.0, 0.025, 0.018, turn_z(-24.0)), Color::srgb(0.28, 0.56, 0.30), crate::content::characters::TURTLE_SKIN, CREAM);
    m.add_box(Vec3::new(0.15, 0.055, 0.012), frame * put(-0.10, 0.225, 0.016, turn_z(12.0)), BRASS);
}

fn luggage(m: &mut MeshData) {
    let g = GROUND;
    // a crate with an opinion about which way is home
    let crate_ = put(-1.52, g + 0.30, -1.52, turn_y(27.0));
    let wood = Color::srgb(0.74, 0.52, 0.34);
    m.add_pillow(Vec3::new(0.34, 0.30, 0.30), 14.0, 3, crate_, wood);
    for y in [-0.235f32, 0.235] {
        m.add_pillow(Vec3::new(0.365, 0.045, 0.325), 12.0, 2, crate_ * at(Vec3::Y * y), tone(wood, 0.78));
    }
    let arrow: Vec<Vec2> = [(0.0, 0.17), (-0.13, 0.03), (-0.05, 0.03), (-0.05, -0.13), (0.05, -0.13), (0.05, 0.03), (0.13, 0.03)].map(Vec2::from).to_vec();
    m.add_extrude(&arrow, 0.012, 0.0, crate_ * put(0.0, 0.0, 0.306, turn_z(-38.0)), CREAM);
    // the bag he packed, and his other boots
    let bag = put(-1.44, g + 0.74, -1.50, turn_y(12.0) * turn_z(5.0));
    m.add_squircle(Vec3::new(0.32, 0.165, 0.20), 2.8, 4, bag, Color::srgb(0.88, 0.64, 0.28));
    for x in [-0.15f32, 0.15] {
        m.add_torus(0.178, 0.018, 28, 6, bag * at(Vec3::X * x).with_rotation(turn_z(90.0)).with_scale(Vec3::new(1.0, 1.0, 1.13)), tone(BRASS, 0.55));
    }
    m.add_torus(0.10, 0.018, 18, 6, bag * at(Vec3::Y * 0.165).with_rotation(turn_x(90.0)), tone(BRASS, 0.55));
    for (x, z, deg) in [(-0.98f32, -1.52f32, -14.0f32), (-0.74, -1.58, 20.0)] {
        let b = put(x, g, z, turn_y(deg));
        m.add_squircle(Vec3::new(0.105, 0.085, 0.155), 2.6, 3, b * at(Vec3::new(0.0, 0.085, 0.045)), Color::srgb(0.92, 0.93, 0.96));
        m.add_lathe(&[(0.085, 0.10), (0.098, 0.22), (0.105, 0.25), (0.085, 0.255), (0.075, 0.20), (0.0, 0.19)], 18, b * at(Vec3::new(0.0, 0.0, -0.02)), Color::srgb(0.34, 0.50, 0.94));
        m.add_pillow(Vec3::new(0.115, 0.030, 0.170), 5.0, 2, b * at(Vec3::new(0.0, 0.028, 0.045)), Color::srgb(0.25, 0.27, 0.36));
    }
}

/// Every home has some.
fn fairy_lights(s: &mut Set) {
    let hang = |t: f32| {
        // three hooks and the droop between them
        let u = (t * 3.0).fract();
        on_wall(-74.0 + 118.0 * t, 2.72 - 0.95 * u * (1.0 - u), 0.13).translation
    };
    let path: Vec<Vec3> = (0..=90).map(|i| hang(i as f32 / 90.0)).collect();
    s.paint.add_tube(&path, &vec![0.011; path.len()], 5, Transform::IDENTITY, Color::srgb(0.16, 0.34, 0.32));
    let hues = [Color::linear_rgb(1.9, 1.15, 0.30), Color::linear_rgb(0.40, 1.65, 1.05), Color::linear_rgb(1.85, 0.62, 1.0), Color::linear_rgb(0.42, 1.0, 1.9)];
    for i in 0..22 {
        let p = hang((i as f32 + 0.5) / 22.0);
        s.paint.add_cylinder(0.017, 0.030, 8, at(p - Vec3::Y * 0.018), Color::srgb(0.16, 0.34, 0.32));
        s.glow.add_ball(Vec3::new(0.027, 0.038, 0.027), 10, 8, at(p - Vec3::Y * 0.062), hues[i % 4]);
    }
}

/// How long its cable is, from the hook in the roof to the shade.
const CABLE: f32 = 1.15;
const HOOK: Vec3 = Vec3::new(0.10, GROUND + 3.72, 0.34);

/// Hung from the origin.
fn lamp() -> Set {
    let mut s = Set::default();
    let m = &mut s.paint;
    m.add_tube(&[Vec3::ZERO, Vec3::Y * -CABLE], &[0.012, 0.012], 6, Transform::IDENTITY, NIGHT);
    let tf = at(Vec3::Y * -CABLE);
    m.add_lathe(&[(0.345, -0.285), (0.350, -0.262), (0.325, -0.225), (0.180, -0.075), (0.080, -0.045), (0.066, 0.020), (0.0, 0.030)], 34, tf, MINT);
    m.add_torus(0.345, 0.016, 34, 8, tf * at(Vec3::Y * -0.275), CREAM);
    s.glow.add_lathe(&[(0.0, -0.095), (0.150, -0.105), (0.310, -0.245), (0.330, -0.272)], 34, tf, Color::linear_rgb(1.75, 1.20, 0.55));
    s.glow.add_ball(Vec3::splat(0.080), 16, 12, tf * at(Vec3::Y * -0.205), Color::linear_rgb(3.6, 3.0, 1.9));
    s
}

// ------------------------------------------------------------------ putting it up

/// Top to bottom.
const FOV: f32 = 31.0;
/// Where the camera stands, and how far to the right of him it looks.
const EYE: Vec3 = Vec3::new(1.26, 0.20, 5.35);
const AIM: Vec3 = Vec3::new(1.26, 0.13, 0.0);

#[derive(Component)]
struct Swings {
    turn: Vec2,
    push: Vec2,
}
#[derive(Component)]
struct Watcher {
    lean: Vec2,
}

/// The room, the lamp, him, and the camera, all of it under `WardrobeScene`.
pub fn open(commands: &mut Commands, cabin: &Cabin) {
    let on = RenderLayers::layer(CABIN);
    let (paint, glow) = (MeshMaterial3d(cabin.paint.clone()), MeshMaterial3d(cabin.glow.clone()));
    commands
        .spawn((WardrobeScene, OnSet(CABIN), Transform::from_translation(STAGE).with_rotation(Quat::from_rotation_y(PI)), Visibility::default()))
        .with_children(|p| {
            p.spawn((Mesh3d(cabin.room.clone()), paint.clone()));
            p.spawn((Mesh3d(cabin.lights.clone()), glow.clone()));
            // the lamp over him: it hangs, so it swings
            p.spawn((Swings { turn: Vec2::new(0.03, 0.0), push: Vec2::ZERO }, Transform::from_translation(HOOK), Visibility::default())).with_children(|p| {
                p.spawn((Mesh3d(cabin.lamp[0].clone()), paint.clone()));
                p.spawn((Mesh3d(cabin.lamp[1].clone()), glow.clone()));
                p.spawn((
                    SpotLight { color: Color::srgb(1.0, 0.80, 0.52), intensity: lumens(3000.0, 2.2), range: 9.0, radius: 0.0, inner_angle: 0.62, outer_angle: 1.05, shadows_enabled: true, ..default() },
                    on.clone(),
                    Transform::from_xyz(0.0, -CABLE - 0.24, 0.0).looking_to(Vec3::NEG_Y, Vec3::Z),
                ));
            });
            // what lights his face comes from this side of the page
            let key = Vec3::new(-2.1, 2.3, 4.0);
            p.spawn((
                SpotLight { color: Color::srgb(1.0, 0.90, 0.74), intensity: lumens(4200.0, key.length()), range: 14.0, radius: 0.0, inner_angle: 0.20, outer_angle: 0.44, shadows_enabled: true, ..default() },
                on.clone(),
                Transform::from_translation(key).looking_at(Vec3::new(0.0, 0.05, 0.0), Vec3::Y),
            ));
            // the night comes in at the window and finds the edge of him, and nothing else: it is
            // aimed, or it would burn out the wall it stands beside
            let night = Vec3::new(1.9, 1.7, -1.9);
            p.spawn((
                SpotLight { color: Color::srgb(0.42, 0.66, 1.0), intensity: lumens(4200.0, night.length()), range: 7.0, radius: 0.0, inner_angle: 0.22, outer_angle: 0.46, shadows_enabled: false, ..default() },
                on.clone(),
                Transform::from_translation(night).looking_at(Vec3::new(0.0, 0.15, 0.0), Vec3::Y),
            ));
            // the fairy lights, all together
            let fairies = Vec3::new(-1.7, 0.9, -1.2);
            p.spawn((PointLight { color: Color::srgb(1.0, 0.60, 0.76), intensity: lumens(900.0, fairies.length()), range: 7.0, shadows_enabled: false, ..default() }, on.clone(), Transform::from_translation(fairies)));
            p.spawn((
                Watcher { lean: Vec2::ZERO },
                Camera3d::default(),
                // over the title's two, which are off
                Camera { order: 2, clear_color: ClearColorConfig::Custom(Color::srgb(0.03, 0.03, 0.08)), ..default() },
                Hdr,
                Tonemapping::AcesFitted,
                Bloom {
                    intensity: config::BLOOM_INTENSITY,
                    prefilter: BloomPrefilter { threshold: config::BLOOM_THRESHOLD, threshold_softness: config::BLOOM_THRESHOLD_SOFTNESS },
                    ..Bloom::NATURAL
                },
                crate::toon::camera_bundle(),
                Projection::from(PerspectiveProjection { fov: FOV.to_radians(), near: 0.1, far: 60.0, ..default() }),
                AmbientLight { color: Color::srgb(0.62, 0.66, 1.0), brightness: 900.0, ..default() },
                OwnLook { saturation: 1.08, exposure: 0.0, ink: Color::srgb(0.055, 0.050, 0.150), px: config::TOON_INK_PX * 1.15, fade: (40.0, 60.0), rim: None },
                on.clone(),
                Transform::from_translation(EYE).looking_at(AIM, Vec3::Y),
            ));
        });
    commands.spawn((WardrobeScene, OnSet(CABIN), Mannequin::default(), Transform::from_translation(STAGE), Visibility::default()));
}

/// A landing is felt in the cable.
fn swing(time: Res<Time<Real>>, feel: Res<Feel>, him: Query<&Mannequin>, mut lamps: Query<(&mut Swings, &mut Transform)>, mut down: Local<bool>) {
    let dt = time.delta_secs().min(0.05);
    let up = him.iter().any(|m| m.in_the_air());
    let landed = *down && !up;
    *down = up;
    for (mut s, mut tf) in &mut lamps {
        if landed {
            s.push += Vec2::new(0.34, 0.16) * feel.shake.clamp(0.0, 1.0);
        }
        // a weight on a string this long, with nobody to stop it for a good while
        let a = -8.5 * s.turn - 0.42 * s.push;
        s.push += a * dt;
        let v = s.push;
        s.turn += v * dt;
        // the ship ticks as it cools: it is never quite still
        let idle = 0.010 * (time.elapsed_secs() * 1.3).sin() * feel.shake.clamp(0.0, 1.0);
        tf.rotation = Quat::from_rotation_z(s.turn.x + idle) * Quat::from_rotation_x(s.turn.y);
    }
}

/// Lean over and there is a little more of the room.
fn watch(time: Res<Time<Real>>, feel: Res<Feel>, finger: Res<crate::ui::finger::Finger>, window: Query<&Window, With<bevy::window::PrimaryWindow>>, mut eyes: Query<(&mut Watcher, &mut Transform)>) {
    let dt = time.delta_secs().min(0.1);
    let want = window
        .single()
        .ok()
        .and_then(|w| finger.pointer(w).map(|c| (c / Vec2::new(w.width().max(1.0), w.height().max(1.0)) * 2.0 - 1.0).clamp(Vec2::NEG_ONE, Vec2::ONE)))
        .unwrap_or(Vec2::ZERO)
        * feel.shake.clamp(0.0, 1.0);
    for (mut w, mut tf) in &mut eyes {
        let lean = w.lean + (want - w.lean) * (1.0 - (-2.4 * dt).exp());
        w.lean = lean;
        let eye = EYE + Vec3::new(lean.x * 0.16, -lean.y * 0.09, 0.0);
        *tf = Transform::from_translation(eye).looking_at(AIM + Vec3::new(lean.x * 0.04, 0.0, 0.0), Vec3::Y);
    }
}
