//! What the three of them look like: turns of dust that climb and go round, each at a speed of its
//! own, on a spine that leans where it is going (it is where the foot will be in a moment: they
//! look before they step). A face that floats on all that and never goes round with it, something on
//! the head, and what they have picked up. When one runs down, all of that comes down with it, and
//! lies about for a while: hats on their brims, tins on their sides, cactuses standing.
//!
//! Something as big as a house that goes where it likes will stand in front of the lens sooner or
//! later: there is a hole in it wherever one has to look through it ([`room`]).

use super::*;
use crate::bits::{Band, Bit, Bits, Shape, CREAM, GOLD};
use crate::content::planets::PlanetKind;
use crate::events::level;
use crate::messages::{Sfx, SfxAt, SfxMsg};
use crate::meshkit::{at, MeshData};
use crate::milo;
use crate::planet::StageScoped;
use crate::player::PlayerRig;
use crate::scenery::kit::Paints;
use bevy::light::NotShadowCaster;
use std::f32::consts::{FRAC_PI_2, PI};

pub fn register(app: &mut App) {
    app.add_systems(Startup, make).add_systems(
        Update,
        (come_and_go, dance, what_is_left, kick_up, where_he_lands)
            .chain()
            .after(super::ride)
            .after(super::lift_proxies)
            .after(crate::bits::step)
            .before(crate::bits::paint)
            .run_if(in_state(crate::AppState::InRun).and(resource_exists::<CurrentPlanet>)),
    );
}

// ─── the costumes ───────────────────────────────────────────────────────────

/// How wide each of them is at `k` of its height, metres from the middle.
fn wide(who: usize, k: f32) -> f32 {
    match who {
        // no hips, and shoulders
        0 => 0.34 + 0.30 * k + 1.05 * k.powf(2.4),
        // all belly
        1 => 0.46 + 0.85 * k + 1.30 * (-((k - 0.42) / 0.25).powi(2)).exp(),
        // a zigzag
        _ => 0.36 + 1.15 * k.powf(1.3),
    }
}

/// How many turns of dust, how high up the face is, and how big what they have on their heads.
const TURNS: [usize; 3] = [12, 8, 10];
const FACE: [f32; 3] = [0.62, 0.47, 0.64];
const HEAD: [f32; 3] = [2.65, 1.25, 1.15];
/// How much of that is left of it once it lies there. (He is not as big as he was, either, and nobody
/// can see over a hat five metres wide.)
const LEFT: f32 = 0.6;
/// The inside of any hat.
const LINING: u32 = 0x33211F;

enum What {
    /// One turn of the dust: where on its way up it began.
    Turn(f32),
    /// The hem of it, `how wide`, dragging over the ground.
    Hem(f32),
    /// Something it has picked up: how high, how far out, from where, how fast round, how big, and
    /// how it will lie there.
    Loot { k: f32, off: f32, from: f32, round: f32, size: f32, lies: Lies },
    Eyes,
    Face,
    Badge,
    Hat,
}

#[derive(Component)]
struct Part {
    who: usize,
    what: What,
}

/// How something comes to rest: how far its middle is over the ground then (of its size), and whether
/// it is on its side.
#[derive(Clone, Copy)]
struct Lies(f32, bool);

/// Lying about, after they have gone.
#[derive(Component)]
struct Lost {
    age: f32,
    size: f32,
    lies: Lies,
}

/// Everything they are made of, modelled before anybody needs it.
#[derive(Resource)]
struct Wardrobe {
    paint: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    turns: [Handle<Mesh>; 3],
    eyes: [Handle<Mesh>; 3],
    faces: [Handle<Mesh>; 3],
    heads: [Handle<Mesh>; 3],
    badge: Handle<Mesh>,
    hats: [Handle<Mesh>; 2],
    tins: [Handle<Mesh>; 2],
    cactus: Handle<Mesh>,
}

fn make(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let p = crate::scenery::paints(PlanetKind::Mars);
    let mut own = |m: MeshData| meshes.add(m.build());
    commands.insert_resource(Wardrobe {
        paint: milo::paint(&mut materials),
        glow: milo::glow(&mut materials),
        // (the palest thing on Mars: in the colours of the rock it takes a moment to see which of the arches out
        // there is walking)
        turns: [0xFFF3DC, 0xF6D8B4, 0xD9A583].map(|c| own(turn(p.lit(c)))),
        eyes: [own(eyes(&p, [(-0.40, 0.0, 0.36), (0.40, 0.0, 0.36)], 0.0)), own(eyes(&p, [(-0.52, 0.10, 0.50), (0.46, -0.06, 0.38)], 0.35)), own(eyes(&p, [(-0.36, 0.0, 0.33), (0.36, 0.0, 0.33)], -0.1))],
        faces: [own(moustache(&p)), own(grin(&p)), own(worry(&p))],
        heads: [own(cowboy(&p, 0x4A2F2A, 0xF2B233)), own(bucket(&p)), own(flower(&p))],
        badge: own(badge(&p)),
        hats: [own(cowboy(&p, 0xF1E3C6, 0xB5462E)), own(cowboy(&p, 0x7A4A32, 0xEBC27A))],
        tins: [own(tin(&p, 0xD8402E)), own(tin(&p, 0x2E7FA8))],
        cactus: own(cactus(&p)),
    });
}

/// One turn of the dust, a metre from the middle to the middle of it. (All they wear is what Milo
/// wears, `milo::paint` and `milo::glow`, so there is nothing new to cook when they come on.)
fn turn(c: Color) -> MeshData {
    // a fat head, and a tail that runs out just before it gets round to it; and by then it is as
    // much higher up as the next one is, so that all of them together are one screw, going up
    const N: usize = 44;
    let along = |i: usize| i as f32 / N as f32;
    let path: Vec<Vec3> = (0..=N)
        .map(|i| {
            let (t, a) = (along(i), along(i) * TAU * 1.06);
            Vec3::new(a.cos(), 0.46 * (t - 0.45), a.sin()) * Vec3::new(1.0 - 0.05 * t, 1.0, 1.0 - 0.05 * t)
        })
        .collect();
    let radii: Vec<f32> = (0..=N).map(|i| 0.24 * (along(i) / 0.10).min(1.0).sqrt() * (1.0 - along(i)).powf(0.42)).collect();
    let mut m = MeshData::new();
    m.add_tube(&path, &radii, 8, Transform::IDENTITY, c);
    m
}

/// Two of them, wherever and however big: (x, y, r). `odd` turns the left one out and the right one
/// in, for somebody who cannot decide what to look at.
fn eyes(p: &Paints, two: [(f32, f32, f32); 2], odd: f32) -> MeshData {
    let mut m = MeshData::new();
    let see = |c: u32| {
        let c = p.glow(c, crate::scenery::kit::Glow::Steady).to_linear();
        Color::linear_rgb(c.red, c.green, c.blue)
    };
    for (i, (x, y, r)) in two.into_iter().enumerate() {
        let side = if i == 0 { -1.0 } else { 1.0 };
        m.add_ellipsoid(Vec3::new(r * 0.82, r, r * 0.42), 3, at(Vec3::new(x, y, 0.0)), see(0xFFFBEF));
        let look = Vec2::new(-side * 0.10 + side * odd, -0.05 - odd * 0.3);
        m.add_ellipsoid(Vec3::new(r * 0.36, r * 0.44, r * 0.18), 2, at(Vec3::new(x + look.x * r * 2.0, y + look.y * r * 2.0, r * 0.32)), see(0x1C1020));
        m.add_ellipsoid(Vec3::new(r * 0.12, r * 0.13, r * 0.08), 1, at(Vec3::new(x + look.x * r * 2.0 - r * 0.12, y + look.y * r * 2.0 + r * 0.17, r * 0.46)), see(0xFFFFFF));
    }
    m
}

/// A stroke of a thick pen, from thin to thick to thin.
fn stroke(m: &mut MeshData, pts: &[Vec3], thick: f32, c: Color) {
    let n = pts.len() - 1;
    let radii: Vec<f32> = (0..=n).map(|i| thick * (0.25 + 0.75 * (i as f32 / n as f32 * PI).sin())).collect();
    m.add_tube(pts, &radii, 6, Transform::IDENTITY, c);
}

/// He has seen a lot, and has a moustache.
fn moustache(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let hair = p.lit(0x4A2F2A);
    for s in [-1.0f32, 1.0] {
        stroke(&mut m, &[Vec3::new(s * 0.12, 0.30, 0.10), Vec3::new(s * 0.42, 0.44, 0.10), Vec3::new(s * 0.80, 0.40, -0.02)], 0.105, hair);
        let half: Vec<Vec3> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                Vec3::new(s * (0.03 + 1.02 * t), -0.46 - 0.16 * (t * PI).sin() + 0.36 * t.powi(3), 0.20 - 0.34 * t * t)
            })
            .collect();
        let radii: Vec<f32> = (0..=8).map(|i| 0.21 * (1.0 - (i as f32 / 8.0)).powf(0.7) + 0.015).collect();
        m.add_tube(&half, &radii, 8, Transform::IDENTITY, hair);
    }
    m
}

/// He is pleased to see everything, and two teeth short.
fn grin(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let dark = p.lit(0x3A1822);
    let k = m.mark();
    // the mouth: a slice of something, open, and what he has for teeth hanging into it
    m.add_ellipsoid(Vec3::new(0.62, 0.44, 0.16), 3, at(Vec3::new(0.0, -0.62, 0.05)), dark);
    m.deform_since(k, |q| Vec3::new(q.x, q.y.min(-0.52 + 0.24 * q.x * q.x), q.z));
    for (x, w) in [(-0.30f32, 0.17f32), (-0.09, 0.19), (0.27, 0.17)] {
        m.add_box(Vec3::new(w, 0.20, 0.10), at(Vec3::new(x, -0.57 + 0.24 * x * x, 0.18)), p.lit(0xFFF3D6));
    }
    for (x, y, tip) in [(-0.62f32, 0.78f32, 0.10f32), (0.50, 0.46, -0.06)] {
        stroke(&mut m, &[Vec3::new(x - 0.34, y - tip, 0.0), Vec3::new(x, y + 0.10, 0.08), Vec3::new(x + 0.34, y + tip, 0.0)], 0.09, p.lit(0x7A3B28));
    }
    m
}

/// He did not ask for any of this.
fn worry(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let ink = p.lit(0x3A1822);
    for s in [-1.0f32, 1.0] {
        stroke(&mut m, &[Vec3::new(s * 0.10, 0.60, 0.06), Vec3::new(s * 0.36, 0.50, 0.06), Vec3::new(s * 0.68, 0.30, -0.04)], 0.085, ink);
    }
    let mouth: Vec<Vec3> = (0..=10).map(|i| i as f32 / 10.0 * 2.0 - 1.0).map(|x| Vec3::new(x * 0.40, -0.58 + 0.07 * (x * 7.5).sin() - 0.05 * x * x, 0.14 - 0.10 * x * x)).collect();
    m.add_tube(&mouth, &[0.055; 11], 6, Transform::IDENTITY, ink);
    m
}

/// A hat that has been in the family. Its brim is one metre from the middle.
fn cowboy(p: &Paints, felt: u32, band: u32) -> MeshData {
    let mut m = MeshData::new();
    let c = p.lit(felt);
    m.add_lathe(&[(0.47, -0.02), (0.55, -0.02), (0.92, 0.0), (1.0, 0.035), (0.92, 0.075), (0.56, 0.06), (0.50, 0.10), (0.47, 0.58), (0.38, 0.72), (0.18, 0.70), (0.0, 0.66)], 32, Transform::IDENTITY, c);
    // (they turn over as they go round, and half of the time it is the hole for the head one sees)
    m.add_lathe(&[(0.0, 0.50), (0.34, 0.48), (0.42, 0.34), (0.445, 0.10)], 32, Transform::IDENTITY, p.lit(LINING));
    m.add_lathe(&[(0.445, 0.10), (0.455, -0.005), (0.47, -0.02)], 32, Transform::IDENTITY, p.lit(band));
    m.add_lathe(&[(0.495, 0.075), (0.535, 0.09), (0.525, 0.22), (0.488, 0.235)], 32, Transform::IDENTITY, p.lit(band));
    m.deform_since(0, |q| {
        let brim = (((q.x * q.x + q.z * q.z).sqrt() - 0.52) / 0.48).clamp(0.0, 1.0);
        let a = q.z.atan2(q.x);
        // up at the sides, down in front and behind; and a crown that has been picked up by its
        // front a great many times
        let top = ((q.y - 0.34) / 0.38).clamp(0.0, 1.0);
        let pinch = top * (0.4 + 0.6 * (q.z / 0.45).clamp(0.0, 1.0));
        let crease = top * (1.0 - (q.x / 0.17).powi(2)).max(0.0);
        Vec3::new(q.x * (1.0 - 0.34 * pinch) * (1.0 - 0.13 * brim), q.y + brim.powf(1.4) * (0.30 * (2.0 * a).cos() - 0.03) - 0.13 * crease, q.z * (1.0 + 0.10 * brim))
    });
    m
}

/// Somebody else's bucket, upside down, its handle round his chin.
fn bucket(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (zinc, dark) = (p.lit(0xB9C4CE), p.lit(0x74808F));
    let aslant = Transform::from_rotation(Quat::from_rotation_z(0.16));
    m.add_lathe(&[(0.94, 0.02), (1.02, 0.0), (1.08, 0.05), (1.02, 0.10), (0.96, 0.12), (0.84, 0.86), (0.88, 0.90), (0.84, 0.96), (0.76, 1.42), (0.66, 1.46), (0.0, 1.44)], 26, aslant, zinc);
    m.add_lathe(&[(0.0, 1.34), (0.64, 1.34), (0.94, 0.02)], 26, aslant, dark);
    let handle: Vec<Vec3> = (0..=16).map(|i| i as f32 / 16.0 * PI).map(|a| Vec3::new(a.cos() * 1.06, 0.12 - 0.92 * a.sin(), 0.34 * a.sin())).collect();
    m.add_tube(&handle, &[0.045; 17], 6, Transform::IDENTITY, dark);
    for s in [-1.0f32, 1.0] {
        m.add_ellipsoid(Vec3::splat(0.12), 2, at(Vec3::new(s * 1.05, 0.13, 0.0)), dark);
    }
    m
}

/// The one nice thing he owns.
fn flower(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    for (n, size, up, c) in [(9usize, 1.0f32, 0.35f32, 0xE8508Fu32), (7, 0.72, 0.75, 0xFF86B4)] {
        for i in 0..n {
            let turn = Quat::from_rotation_y((i as f32 + size) / n as f32 * TAU);
            let petal = Transform::from_rotation(turn * Quat::from_rotation_x(-up)) * at(Vec3::new(0.0, 0.05, 0.52 * size));
            m.add_ellipsoid(Vec3::new(0.24, 0.07, 0.50) * size, 2, petal, p.lit(c));
        }
    }
    m.add_ellipsoid(Vec3::new(0.26, 0.20, 0.26), 2, at(Vec3::Y * 0.20), p.lit(0xFFD34E));
    m
}

fn badge(p: &Paints) -> MeshData {
    let star: Vec<Vec2> = (0..10).map(|i| Vec2::from_angle(TAU * (0.25 + i as f32 / 10.0)) * if i % 2 == 0 { 0.46 } else { 0.20 }).collect();
    let mut m = MeshData::new();
    m.add_extrude(&star, 0.12, 0.03, Transform::from_rotation(Quat::from_rotation_z(-0.14)), p.lit(0xF2B233));
    for i in 0..5 {
        m.add_ellipsoid(Vec3::splat(0.075), 1, at((Vec2::from_angle(TAU * (0.25 + i as f32 / 5.0) - 0.14) * 0.46).extend(0.06)), p.lit(0xFFE08A));
    }
    m
}

/// Beans, by the look of it.
fn tin(p: &Paints, label: u32) -> MeshData {
    let mut m = MeshData::new();
    let zinc = p.lit(0xD3DCE4);
    m.add_lathe(&[(0.0, -0.5), (0.36, -0.5), (0.38, -0.46), (0.35, -0.42), (0.35, 0.42), (0.38, 0.46), (0.36, 0.5), (0.31, 0.5), (0.31, 0.40), (0.0, 0.40)], 18, Transform::IDENTITY, zinc);
    m.add_lathe(&[(0.355, -0.34), (0.372, -0.33), (0.372, 0.33), (0.355, 0.34)], 18, Transform::IDENTITY, p.lit(label));
    m.add_ellipsoid(Vec3::new(0.20, 0.20, 0.05), 2, at(Vec3::new(0.0, 0.0, 0.355)), p.lit(0xFFF3D6));
    // the lid, up on its hinge
    m.add_cylinder(0.33, 0.03, 16, Transform::from_xyz(0.0, 0.72, -0.40).with_rotation(Quat::from_rotation_x(-1.15)), zinc);
    m
}

fn cactus(p: &Paints) -> MeshData {
    let mut m = MeshData::new();
    let (green, spine) = (p.lit(0x3FA98B), p.lit(0xE9F6DE));
    let k = m.mark();
    m.add_lathe(&[(0.0, 0.0), (0.17, 0.0), (0.22, 0.20), (0.24, 0.85), (0.20, 1.16), (0.11, 1.32), (0.0, 1.36)], 24, Transform::IDENTITY, green);
    m.deform_since(k, |q| {
        let rib = 1.0 + 0.10 * (8.0 * q.z.atan2(q.x)).cos();
        Vec3::new(q.x * rib, q.y, q.z * rib)
    });
    for (s, y, high) in [(-1.0f32, 0.62f32, 0.42f32), (1.0, 0.46, 0.60)] {
        let path = [Vec3::new(s * 0.18, y, 0.0), Vec3::new(s * 0.36, y + 0.01, 0.0), Vec3::new(s * 0.47, y + 0.10, 0.0), Vec3::new(s * 0.49, y + 0.26, 0.0), Vec3::new(s * 0.49, y + high, 0.0)];
        m.add_tube(&path, &[0.115, 0.12, 0.125, 0.125, 0.10], 9, Transform::IDENTITY, green);
    }
    for i in 0..22 {
        let (a, y) = (i as f32 * 2.399, 0.12 + 1.08 * (i as f32 * 0.618).fract());
        let out = Vec3::new(a.cos(), 0.12, a.sin()).normalize();
        m.add_cone(0.018, 0.15, 3, Transform::from_translation(Vec3::new(a.cos() * 0.24, y, a.sin() * 0.24)).with_rotation(Quat::from_rotation_arc(Vec3::Y, out)), spine);
    }
    for i in 0..6 {
        let turn = Quat::from_rotation_y(i as f32 / 6.0 * TAU);
        m.add_ellipsoid(Vec3::new(0.05, 0.03, 0.10), 1, Transform::from_translation(Vec3::Y * 1.36) * Transform::from_rotation(turn * Quat::from_rotation_x(-0.6)) * at(Vec3::Z * 0.09), p.lit(0xFF86B4));
    }
    // (about its middle, because it is going to be turned round a lot)
    m.deform_since(0, |q| q - Vec3::Y * 0.68);
    m
}

// ─── on stage ───────────────────────────────────────────────────────────────

/// They come when it begins, and when it is over only what they dropped is left.
fn come_and_go(mut commands: Commands, event: Res<Event>, things: Res<Wardrobe>, parts: Query<(Entity, &Part)>, mut here: Local<Option<u32>>) {
    let on = event.on(EventKind::Devils);
    if on.map(|o| o.seed) == *here {
        return;
    }
    *here = on.map(|o| o.seed);
    for (i, (e, part)) in parts.iter().enumerate() {
        let dropped = match part.what {
            // (a brim goes down in front and behind, and that is what it stands on)
            What::Hat => Some((HEAD[part.who] * LEFT, Lies([0.26, 0.02, 0.05][part.who], false))),
            What::Loot { size, lies, .. } => Some((size, lies)),
            _ => None,
        };
        if let (Some((size, lies)), None) = (dropped, on) {
            // (they will not all be gone in the same moment. And if it is over because this world is, all of
            // them have just been swept off it)
            commands.entity(e).try_remove::<(Part, NotShadowCaster)>().try_insert((Lost { age: -0.13 * (i % 12) as f32, size, lies }, Visibility::Inherited));
        } else {
            commands.entity(e).try_despawn();
        }
    }
    let Some(on) = on else { return };
    for who in 0..DEVILS.len() {
        let mut put = |what: What, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>| {
            // (the dust has a shadow, and what he has on his head. The rest is small and goes round in
            // that one; and whatever throws one is drawn three times)
            let small = !matches!(what, What::Turn(_) | What::Hem(_) | What::Hat);
            let part = commands.spawn((Part { who, what }, Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::from_scale(Vec3::ZERO), StageScoped)).id();
            if small {
                commands.entity(part).insert(NotShadowCaster);
            }
        };
        for i in 0..TURNS[who] {
            put(What::Turn(i as f32 / TURNS[who] as f32), &things.turns[[0, 1, 2, 1][(i + who) % 4]], &things.paint);
        }
        for (i, w) in [0.82f32, 0.56].into_iter().enumerate() {
            put(What::Hem(w), &things.turns[1 + i], &things.paint);
        }
        put(What::Eyes, &things.eyes[who], &things.glow);
        put(What::Face, &things.faces[who], &things.paint);
        put(What::Hat, &things.heads[who], &things.paint);
        if who == 0 {
            put(What::Badge, &things.badge, &things.paint);
        }
        let (hat, tin, cactus) = ([&things.hats[0], &things.hats[1]], [&things.tins[0], &things.tins[1]], &things.cactus);
        let n = [7usize, 10, 8][who];
        for i in 0..n {
            let die = |k: u32| on.roll((who * 32 + i) as u32, 40 + k);
            // (a hat on its brim, a tin on its side, and a cactus wherever it is)
            let (on_brim, on_side, planted) = (Lies(0.26, false), Lies(0.35, true), Lies(0.52, false));
            let (mesh, size, lies) = match (who, i) {
                (0, 0..5) => (hat[i % 2], 0.62, on_brim),
                (0, 5) | (2, 0) => (tin[i % 2], 0.62, on_side),
                (1, 0) => (hat[1], 0.62, on_brim),
                (1, 1) | (0, _) => (cactus, 0.80, planted),
                (1, _) => (tin[i % 2], 0.66, on_side),
                _ => (cactus, 0.95, planted),
            };
            let k = 0.10 + 0.84 * (i as f32 + 0.6 * die(0)) / n as f32;
            put(What::Loot { k, off: 0.45 + 0.55 * die(1), from: i as f32 * 2.399, round: 4.4 - 1.6 * k + 0.8 * die(2), size: size * (0.85 + 0.35 * die(3)), lies }, mesh, &things.paint);
        }
    }
}

/// A point of devil `who`'s spine, `k` of the way up, and which way it goes there.
struct Spine<'a> {
    on: &'a On,
    planet: &'a CurrentPlanet,
    who: usize,
    /// How far he has come up, how far he has run down again, and how much of him that leaves.
    come: f32,
    spent: f32,
    up: f32,
    foot: Vec3,
    ground: f32,
}

impl<'a> Spine<'a> {
    fn of(on: &'a On, planet: &'a CurrentPlanet, who: usize) -> Self {
        let foot = foot(on, who, on.age, planet.radius, false);
        let (come, spent) = come_and_spent(on, who);
        Self { on, planet, who, come, spent, up: come * (1.0 - spent), foot, ground: planet.surface(foot) }
    }

    fn at(&self, k: f32) -> Vec3 {
        // it is over the place where it is going to be
        let ahead = foot(self.on, self.who, self.on.age + 0.42 * k * self.up, self.planet.radius, true);
        let k2 = (k * 1.25).clamp(0.0, 1.0);
        let dir = self.foot.lerp(ahead, k2 * k2 * (3.0 - 2.0 * k2)).normalize_or(self.foot);
        // and it sways, as anybody would
        let (t, b) = sphere::tangent_frame(self.foot);
        let (a, w) = (self.on.age * (1.9 + 0.5 * self.who as f32) + self.who as f32 * 2.0, 0.34 * k * self.up);
        dir * (self.ground + DEVILS[self.who].high * k * self.up) + (t * (a + k * 2.4).sin() + b * (a * 0.8 + k * 3.1).cos()) * w
    }

    fn along(&self, k: f32) -> Vec3 {
        let (a, b) = ((k - 0.06).max(0.0), (k + 0.06).min(1.0));
        (self.at(b) - self.at(a)).normalize_or(self.foot)
    }

    fn wide(&self, k: f32) -> f32 {
        wide(self.who, k) * (0.30 + 0.70 * self.up)
    }
}

/// +Y along `up`, +Z along `fwd` as far as that goes: the way every model here is built.
fn facing(up: Vec3, fwd: Vec3) -> Quat {
    sphere::frame_quat(up, -fwd)
}

/// How much of something so `wide` may be at `c`: nothing right in front of the lens, and nothing
/// between the lens and him.
fn room(c: Vec3, wide: f32, eye: Vec3, him: Vec3) -> f32 {
    let line = him - eye;
    let k = ((c - eye).dot(line) / line.length_squared().max(1e-4)).clamp(0.0, 0.88);
    ramp(wide + 0.2, wide + 1.5, c.distance(eye + line * k)).min(ramp(wide + 0.7, wide + 3.2, c.distance(eye)))
}

#[allow(clippy::type_complexity)]
fn dance(
    event: Res<Event>,
    planet: Res<CurrentPlanet>,
    cam: Query<&Transform, (With<PlayerRig>, Without<Part>)>,
    me: Query<&Transform, (With<LocalPlayer>, Without<PlayerRig>, Without<Part>)>,
    mut look: Local<[Vec3; 3]>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility)>,
) {
    let (Some(on), Ok(cam)) = (event.on(EventKind::Devils), cam.single()) else { return };
    let eye = cam.translation;
    let him = me.iter().next().map_or(eye, |tf| tf.translation + tf.translation.normalize_or_zero() * 0.9);
    let spines: Vec<Spine> = (0..DEVILS.len()).map(|i| Spine::of(on, &planet, i)).collect();
    for (i, s) in spines.iter().enumerate() {
        // He looks where he goes, but never so far round that whoever is watching could not see his
        // face: it is not joined on to anything.
        let up = s.foot;
        let go = level(going(on, i, planet.radius), up);
        let us = level(cam.translation - up * s.ground, up);
        let off = us.cross(go).dot(up).atan2(us.dot(go)).clamp(-0.95, 0.95);
        let want = Quat::from_axis_angle(up, off) * us;
        let was = level(look[i], up);
        look[i] = if was == Vec3::ZERO { want } else { was.lerp(want, 0.12).normalize_or(want) };
    }
    let age = on.age;
    // Across the valley one of them is as big as a thumb, and who it is has to be seen from there: what they
    // wear and what they carry is drawn larger the farther off they are.
    let far: Vec<f32> = spines.iter().map(|s| ramp(22.0, 62.0, eye.distance(s.at(0.5)))).collect();
    let gone = |s: &Spine| eye.angle_between(s.foot) > crate::ground::seen_from(eye.length(), planet.radius, 6.0 + 1.3 * DEVILS[s.who].high) + 0.05;
    let gone: Vec<bool> = spines.iter().map(gone).collect();
    for (part, mut tf, mut vis) in &mut parts {
        let s = &spines[part.who];
        let (who, up) = (part.who, s.up);
        // (not before he has got up; then not a moment longer than he stands, but for what he drops; and
        // never when he is behind the world, hat and all)
        let there = if matches!(part.what, What::Hat | What::Loot { .. }) { s.come } else { up };
        let drawn = there > 0.001 && !gone[who];
        vis.set_if_neq(if drawn { Visibility::Inherited } else { Visibility::Hidden });
        if !drawn {
            continue;
        }
        *tf = match part.what {
            What::Turn(from) => {
                // they climb: out of the ground at the bottom, gone at the top
                let k = (from + age * [0.085, 0.13, 0.10][who]).fract();
                let there = (k / 0.07).min(1.0) * ((1.0 - k) / 0.10).min(1.0);
                let high = DEVILS[who].high * up / TURNS[who] as f32;
                let w = s.wide(k);
                let y = s.along(k);
                let (t, b) = sphere::tangent_frame(s.foot);
                // one of them has no idea how to be round
                let jag = if who == 2 { (t * 0.24 + b * 0.10) * if ((from * TURNS[2] as f32).round() as i32) % 2 == 0 { up } else { -up } } else { Vec3::ZERO };
                let spin = from * 40.0 + age * (3.6 + 4.2 / (0.4 + w));
                Transform {
                    translation: s.at(k) + jag,
                    rotation: facing(y, t) * Quat::from_rotation_y(spin) * Quat::from_rotation_x(0.10 * (from * 17.0).sin()),
                    scale: Vec3::new(w, (high * 2.45) * (0.25 + 0.75 * there), w) * (0.35 + 0.65 * there),
                }
            }
            What::Hem(w) => {
                let r = DEVILS[who].reach * w * (0.4 + 0.6 * up);
                Transform {
                    translation: s.at(0.0) + s.foot * (0.20 + 0.30 * (1.0 - w)),
                    rotation: facing(s.foot, sphere::tangent_frame(s.foot).0) * Quat::from_rotation_y(age * (5.0 + 5.0 * (1.0 - w)) + w * 9.0) * Quat::from_rotation_z(0.05),
                    scale: Vec3::new(r, 0.95 * up, r),
                }
            }
            What::Loot { k, off, from, round, size, .. } => {
                let a = from + age * round;
                let (t, b) = sphere::tangent_frame(s.foot);
                // (it goes round the way the dust does: `add_tube`'s head leads)
                let out = t * a.cos() + b * a.sin();
                let bob = 0.35 * (age * 2.2 + from).sin();
                // when there is nothing to hold it any more it flies off to the side
                let flung = s.spent * (0.8 + 2.0 * off);
                let mut c = s.at(k) + out * (s.wide(k) + off * (0.4 + 0.6 * s.come) + flung) + s.foot * (bob * up + 0.25);
                if s.spent > 0.0 {
                    // (and out there the ground is not as high as it was under his foot)
                    let d = c.normalize_or(s.foot);
                    c += d * (planet.surface(d) - s.ground) * s.spent;
                }
                Transform {
                    translation: c,
                    rotation: facing(s.foot, out) * Quat::from_rotation_x(age * 2.7 * up + from) * Quat::from_rotation_z(age * 1.9 * up),
                    scale: Vec3::splat(size * (0.2 + 0.8 * s.come) * (1.0 + 0.9 * far[who] * up)),
                }
            }
            What::Eyes | What::Face => {
                let k = FACE[who];
                let y = s.along(k);
                let f = level(look[who], y);
                let mut scale = Vec3::splat([1.05, 1.0, 0.95][who] * (0.2 + 0.8 * up) * (1.0 + 0.55 * far[who]));
                if matches!(part.what, What::Eyes) {
                    let shut = (age * 0.31 + who as f32 * 0.37).fract();
                    if shut < 0.035 {
                        scale.y *= 0.12;
                    }
                }
                Transform { translation: s.at(k) + f * (s.wide(k) + 0.10), rotation: facing(y, f), scale }
            }
            What::Badge => {
                let k = 0.40;
                let y = s.along(k);
                let f = Quat::from_axis_angle(y, -0.5) * level(look[who], y);
                Transform { translation: s.at(k) + f * (s.wide(k) + 0.14), rotation: facing(y, f), scale: Vec3::splat(up) }
            }
            What::Hat => {
                // it rides a little above, and comes down like a leaf when there is nothing under it
                let y = s.along(1.0);
                let f = level(look[who], y);
                let loose = 1.0 - up;
                let rock = (age * 5.2).sin() * 0.42 * loose + (age * 3.3).sin() * 0.05;
                let hop = 0.10 * (age * 6.1).sin().abs() * up;
                let size = HEAD[who] * (0.35 + 0.65 * (on.age / 1.4).min(1.0)) * (1.0 - (1.0 - LEFT) * s.spent) * (1.0 + [0.35, 0.6, 0.8][who] * far[who] * up);
                Transform {
                    translation: s.at(1.0) + y * (hop - 0.25 * up) + s.foot * 0.06,
                    rotation: facing(y, f) * Quat::from_rotation_z(rock) * Quat::from_rotation_x(rock * 0.6 - 0.08 * up),
                    scale: Vec3::splat(size),
                }
            }
        };
        // (things as wide as they are long, but for the dust, which says how wide it is)
        let wide = match part.what {
            What::Eyes | What::Face => 0.9,
            What::Loot { size, .. } => 0.5 * size,
            _ => tf.scale.x,
        };
        let left = room(tf.translation, wide, eye, him);
        tf.scale *= left;
    }
}

/// What they dropped lies about, and is gone when nobody is looking any more.
#[allow(clippy::type_complexity)]
fn what_is_left(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    cam: Query<&Transform, (With<PlayerRig>, Without<Lost>)>,
    me: Query<&Transform, (With<LocalPlayer>, Without<PlayerRig>, Without<Lost>)>,
    mut q: Query<(Entity, &mut Lost, &mut Transform)>,
) {
    let eye = cam.iter().next().map(|tf| tf.translation);
    let him = me.iter().next().map(|tf| tf.translation + tf.translation.normalize_or_zero() * 0.9);
    for (e, mut l, mut tf) in &mut q {
        l.age += time.delta_secs();
        let up = tf.translation.normalize_or(Vec3::Y);
        let Lies(over, side) = l.lies;
        let floor = planet.surface_point(up) + up * (over * l.size);
        tf.translation = tf.translation.lerp(floor, (time.delta_secs() * 9.0).min(1.0));
        let lies = sphere::frame_quat(up, tf.rotation * Vec3::NEG_Z) * Quat::from_rotation_z(if side { FRAC_PI_2 } else { 0.0 });
        tf.rotation = tf.rotation.slerp(lies, (time.delta_secs() * 6.0).min(1.0));
        let going = ((l.age - 6.0) / 0.35).clamp(0.0, 1.0);
        // (one could lose him behind the sheriff's)
        let room = eye.zip(him).filter(|_| l.size > 1.0).map_or(1.0, |(eye, him)| room(tf.translation, l.size, eye, him));
        tf.scale = Vec3::splat(l.size * (1.0 - going) * room);
        if going >= 1.0 {
            let (at, size) = (tf.translation, l.size);
            crate::fx::draw(&mut commands, move |b| b.dust(at, up, Vec3::ZERO, 4, 1.6, 0.35 + 0.2 * size));
            commands.entity(e).try_despawn();
        }
    }
}

/// The dust they raise, the light on it, and the ring that says how near is near enough.
fn kick_up(time: Res<Time>, event: Res<Event>, planet: Res<CurrentPlanet>, me: Query<&Player, With<LocalPlayer>>, up_there: Query<(&GlobalTransform, &Player, &MoveTech, Entity)>, mut owed: Local<f32>, mut bits: ResMut<Bits>) {
    // whoever is on his way up takes some of it with him
    for (tf, p, tech, e) in &up_there {
        if !tech.lofted || p.vel_r < 3.0 {
            continue;
        }
        let (at, up, t) = (tf.translation(), p.dir, time.elapsed_secs());
        let (a, b) = sphere::tangent_frame(up);
        let long = (p.vel_r * 0.16).min(p.height);
        bits.of(e, |bits| {
            for side in [0.0f32, PI] {
                let pts = (0..=12).map(|i| {
                    let k = i as f32 / 12.0;
                    let turn = t * 15.0 - k * 5.5 + side;
                    at - up * (0.3 + long * k) + (a * turn.cos() + b * turn.sin()) * (0.55 + 0.5 * k)
                });
                bits.ribbon(pts, 0.26, CREAM * 1.1, 0.6);
            }
        });
    }
    let (Some(on), Some(me)) = (event.on(EventKind::Devils), me.iter().next()) else { return };
    let dt = time.delta_secs();
    *owed = (*owed + dt * 15.0).min(3.0);
    let puffs = *owed as usize;
    *owed -= puffs as f32;
    for i in 0..DEVILS.len() {
        let s = Spine::of(on, &planet, i);
        if s.up < 0.02 || sphere::arc_dist(me.dir, s.foot, planet.radius) > 75.0 {
            continue;
        }
        let up = s.foot;
        let (t, b) = sphere::tangent_frame(up);
        let (dust, age) = (bits.dust, on.age);
        // (his colour, not danger's: nobody is hurt by it. It is out before there is anything to touch)
        let ready = if on.at_work() { 1.0 } else { 0.45 };
        bits.band(Band { dir: up, radius: DEVILS[i].reach * (0.5 + 0.5 * s.up), line: 0.13, inner: 0.9, col: CREAM * 1.15, alpha: 0.75 * ready * s.up, wash: 0.10, teeth: 0, turn: age });
        for (n, lap) in [(0u32, 0.0f32), (1, 2.6)] {
            let from = age * (7.4 - n as f32) + lap;
            let pts = (0..=16).map(|j| {
                let j = j as f32 / 16.0;
                let (k, a) = (0.06 + 0.26 * n as f32 + 0.40 * (1.0 - j), from - j * 4.2);
                s.at(k) + (t * a.cos() + b * a.sin()) * (s.wide(k) * 1.12 + 0.22)
            });
            bits.ribbon(pts, 0.22, CREAM * 1.05, 0.55 * s.up);
        }
        for _ in 0..puffs {
            let a = rand::random::<f32>() * TAU;
            let (out, round) = (t * a.cos() + b * a.sin(), t * -a.sin() + b * a.cos());
            let r = DEVILS[i].reach * (0.35 + 0.6 * rand::random::<f32>());
            let v = round * 5.2 + out * 1.3 + up * (0.6 + 1.5 * rand::random::<f32>());
            bits.add(
                Bit::new(Shape::Puff, planet.surface_point(up) + out * r + up * 0.25, up, 0.42 + 0.40 * rand::random::<f32>(), 0.75, dust * 1.12)
                    .to(dust * 0.9)
                    .vel(v)
                    .drag(1.6)
                    .spin(a, 0.0)
                    .filler(),
            );
        }
    }
}

/// Up there he has all the time in the world to choose: what he would come down on if he slammed now.
fn where_he_lands(me: Query<(&Player, &MoveTech), With<LocalPlayer>>, time: Res<Time>, mut bits: ResMut<Bits>) {
    for (p, tech) in &me {
        if !tech.lofted || p.height < 1.0 {
            continue;
        }
        let radius = crate::techs::slam_reach(DEVIL_SLAM_POWER).radius;
        let k = ramp(1.5, 6.0, p.height);
        let sure = tech.slam.is_some();
        let col = if sure { GOLD * 1.5 } else { CREAM * 1.15 };
        bits.band(Band { dir: p.dir, radius: radius * (0.72 + 0.28 * k), line: 0.20, inner: 1.6, col, alpha: 0.85 * k, wash: 0.10, teeth: 0, turn: 0.0 });
        bits.band(Band { dir: p.dir, radius: 0.55 + 0.10 * (time.elapsed_secs() * 6.0).sin(), line: 0.16, inner: 0.3, col, alpha: k, wash: 0.0, teeth: 0, turn: 0.0 });
    }
}

/// Somebody has been thrown: what there is to see and hear of it where he was. (`who` is his body, if
/// this machine moves it.)
pub fn thrown(commands: &mut Commands, who: Option<Entity>, mine: bool, at: Vec3, up: Vec3) {
    crate::fx::draw(commands, move |b| {
        let all = |b: &mut Bits| {
            b.ring(at + up * 0.15, up, 3.4, 0.34, 0.20, CREAM);
            b.dust(at, up, up * 2.0, 12, 5.5, 0.62);
            b.cheer(at + up * 0.5, up, 5, 9.0, CREAM);
        };
        match who {
            Some(who) => b.of(who, all),
            None => all(b),
        }
    });
    let placed = |sfx| who.map_or(SfxAt::new(sfx, at), |w| SfxAt::of(w, sfx, at));
    commands.write_message(SfxAt { db: 5.0, pitch: -3.0, ..placed(Sfx::Whoosh) });
    if mine {
        commands.write_message(SfxMsg(Sfx::Whoa));
        commands.queue(|w: &mut World| {
            if let Some(mut s) = w.get_resource_mut::<crate::fx::Shake>() {
                s.add(0.28);
            }
        });
    } else {
        commands.write_message(placed(Sfx::Whoa));
    }
}
