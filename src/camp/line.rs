//! THE PHOTOGRAPHS on the washing line: his last runs. (`docs/ACT_THREE.md` §3)
//!
//! What is remembered of a run is in the save (`save::past`): which suit, what he had on, how far, how
//! long, and who got him. Out of that a picture is taken again on a small set of its own ([`sets::BOOTH`]),
//! one after the other, while the curtain is still down: him, running at the lens, in that suit; the
//! place behind him; and right behind him whoever it was, a moment before. If he got home there is
//! nobody behind him. Under it he has written which one that was.
//!
//! A postcard, when there are any, hangs between them: [`Card`] has room for it, and `house::CARDS`
//! says how much room there is on the line.

use super::house::{self, Does, Stand, Thing, Yard};
use super::looks;
use crate::content::planets::PlanetKind;
use crate::horde::{self, Body};
use crate::met::Who;
use crate::milo::{self, Drive, Face, Puppet, Still};
use crate::save::{MetaSave, Past};
use crate::scenery::kit::{turn_x, turn_y, Dice};
use crate::scenery::Tins;
use crate::sets::{OnSet, OwnLook, BOOTH};
use crate::ui::ink::{wash, Board};
use crate::ui::lettering::Hand;
use crate::ui::stock;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::view::Hdr;
use std::f32::consts::PI;

/// Of the whole card: where the picture is on it, from the left and from the bottom, and how large.
const PICTURE: Rect = Rect { min: Vec2::new(0.07, 0.245), max: Vec2::new(0.93, 0.945) };
const WORDS: Rect = Rect { min: Vec2::new(0.07, 0.03), max: Vec2::new(0.93, 0.235) };
/// The picture's own size, pixels.
const PX: (u32, u32) = (400, 378);
/// Where the booth is.
const STAGE: Vec3 = Vec3::new(0.0, -2600.0, 0.0);
/// How many pictures the camera looks before the shutter goes: the first time everything on the set has
/// to be made ready first.
const LOOKS: (u32, f32) = (6, 0.12);
const FIRST: (u32, f32) = (40, 1.6);

/// What is written on one, and what is on it.
#[derive(Clone, PartialEq, Debug)]
struct Shot {
    past: Past,
    words: [String; 2],
}

/// The pictures there are. They stay as they are until there is another run to remember.
#[derive(Resource, Default)]
pub struct Album {
    shots: Vec<Shot>,
    pictures: Vec<Handle<Image>>,
    prints: Vec<Handle<StandardMaterial>>,
    words: Vec<Handle<StandardMaterial>>,
    /// Which one is on the set, since how many pictures, for how long; and how many have been taken.
    at: usize,
    seen: (u32, f32),
    set: Option<Entity>,
    /// Seconds since each was taken: it takes a while to come out.
    age: Vec<f32>,
}

/// What he writes under it.
fn words(past: &Past, before: Option<&Past>) -> [String; 2] {
    let world = past.to.map_or("somewhere".into(), |w| w.def().name.to_lowercase());
    let clock = format!("{}:{:02}", past.secs as u32 / 60, past.secs as u32 % 60);
    if past.home {
        return ["home!!".into(), format!("{} bonks. {clock}", past.bonks)];
    }
    let who = match past.got_by {
        Some(w) if before.is_some_and(|b| b.got_by == Some(w)) => format!("{}. again", w.name().to_lowercase()),
        Some(w) => w.name().to_lowercase(),
        None => "no idea what that was".into(),
    };
    [who, format!("{world}, {clock}")]
}

fn album(save: &MetaSave) -> Vec<Shot> {
    // (the last one first)
    let runs: Vec<&Past> = save.runs.iter().filter(|r| r.whole()).rev().take(house::CARDS).collect();
    runs.iter().enumerate().map(|(i, r)| Shot { past: (*r).clone(), words: words(r, runs.get(i + 1).copied()) }).collect()
}

/// Part of a card (0..1 across and up from its lower left corner), following the way the paper has curled.
fn on_the_card(at: Rect, lift: f32) -> Mesh {
    let mut m = crate::meshkit::MeshData::new();
    let size = house::CARD;
    let f = |u: f32, v: f32| {
        let (x, y) = (at.min.x + at.width() * u, at.min.y + at.height() * v);
        Vec3::new((x - 0.5) * size.x, (y - 1.0) * size.y, looks::curl_of(x, y) + lift)
    };
    m.add_patch(5, 5, f, Transform::IDENTITY, Color::WHITE);
    m.uv_since(0, |_, p| Vec2::new((p.x / size.x + 0.5 - at.min.x) / at.width(), 1.0 - (p.y / size.y + 1.0 - at.min.y) / at.height()));
    m.build()
}

/// A line or two in his hand, on paper.
fn written(lines: &[String; 2]) -> Image {
    let (w, h) = (100.0f32, 100.0 * (WORDS.height() * house::CARD.y) / (WORDS.width() * house::CARD.x));
    let mut b = Board::new(420, (420.0 * h / w) as usize, w);
    b.fill(&crate::ui::ink::slab(Vec2::ZERO, Vec2::new(w, h), 0.0), 0xFFFBF0);
    for (i, line) in lines.iter().enumerate() {
        let size = if i == 0 { 9.0 } else { 6.4 };
        let long = stock::length(line, Hand::Milo, size, 1.25, 0.9);
        // (a long name is written smaller)
        let k = (90.0 / long.max(1.0)).min(1.0);
        let y = if i == 0 { -h * 0.5 + 12.2 } else { h * 0.5 - 4.0 };
        let ink = if i == 0 { wash(0x2B2A4E, 1.0) } else { wash(0x6A6890, 1.0) };
        stock::write(&mut b, line, Hand::Milo, size * k, (1.35 - 0.25 * i as f32) * k.max(0.8), 0.9 * k, ink, |x| (Vec2::new(-46.0 + x, y + 0.5 * (x * 0.13).sin()), 0.02));
    }
    crate::ui::logo::picture(&b)
}

/// Every new yard gets the cards that there are; and a new run means new pictures.
#[allow(clippy::too_many_arguments)]
pub fn hang(
    mut commands: Commands,
    save: Res<MetaSave>,
    tins: Option<Res<Tins>>,
    mut album_: ResMut<Album>,
    mut yards: Query<(Entity, &mut Yard, Option<&Children>)>,
    cards: Query<&Stand>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
) {
    let Some(tins) = tins else { return };
    let shots = album(&save);
    if album_.shots != shots {
        if let Some(set) = album_.set.take() {
            commands.entity(set).despawn();
        }
        let n = shots.len();
        let paper = |paints: &mut Assets<StandardMaterial>, image: Handle<Image>, c: Color| {
            paints.add(StandardMaterial { base_color: c, base_color_texture: Some(image), perceptual_roughness: 1.0, reflectance: 0.0, ..default() })
        };
        let pictures: Vec<Handle<Image>> = (0..n).map(|_| crate::sets::screen(&mut images, PX.0, PX.1)).collect();
        let prints = pictures.iter().map(|p| paper(&mut paints, p.clone(), Color::linear_rgb(0.02, 0.03, 0.03))).collect();
        let words = shots.iter().map(|s| { let w = images.add(written(&s.words)); paper(&mut paints, w, Color::WHITE) }).collect();
        *album_ = Album { shots, pictures, prints, words, at: 0, seen: (0, 0.0), set: None, age: vec![-1.0; n] };
        for (_, mut y, kids) in &mut yards {
            // (whatever hangs there is out of date)
            for e in kids.into_iter().flatten().filter(|e| cards.get(**e).is_ok_and(|s| matches!(s.what, Thing::Card(_)))) {
                commands.entity(*e).despawn();
            }
            y.cards = None;
        }
    }
    for (yard, mut y, _) in &mut yards {
        if !y.up() || y.cards.is_some() {
            continue;
        }
        y.cards = Some(album_.shots.len());
        let planet = crate::planet::CurrentPlanet::from_kind(PlanetKind::Camp);
        let site = house::Site { planet: &planet };
        let p = crate::scenery::paints(PlanetKind::Camp);
        let back = meshes.add(crate::scenery::mesh(looks::card_back(&p, house::CARD.x, house::CARD.y)));
        let (print, line) = (meshes.add(on_the_card(PICTURE, 0.004)), meshes.add(on_the_card(WORDS, 0.004)));
        for i in 0..album_.shots.len() {
            let home = house::card_at(&site, i);
            let card = commands.spawn((Stand { what: Thing::Card(i), home, about: Vec3::ZERO }, home, Visibility::Inherited, ChildOf(yard))).id();
            commands.spawn((Does::Hangs(i as f32 + 1.0), Mesh3d(back.clone()), MeshMaterial3d(tins.close.clone()), Transform::IDENTITY, ChildOf(card))).with_children(|c| {
                c.spawn((Mesh3d(print.clone()), MeshMaterial3d(album_.prints[i].clone())));
                c.spawn((Mesh3d(line.clone()), MeshMaterial3d(album_.words[i].clone())));
            });
        }
    }
}

/// One after the other: put him there, look, shut the shutter, clear the set.
pub fn develop(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut a: ResMut<Album>,
    assets: Option<Res<crate::enemies::EnemyAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
) {
    let a = a.bypass_change_detection();
    let dt = time.delta_secs();
    for (age, print) in a.age.iter_mut().zip(&a.prints) {
        if (0.0..4.0).contains(age) {
            *age += dt.min(0.1);
            let k = super::smooth(*age / 3.2);
            if let Some(p) = paints.get_mut(print) {
                p.base_color = Color::linear_rgb(0.02 + 0.98 * k, 0.03 + 0.97 * k.powf(0.8), 0.03 + 0.97 * k.powf(1.25));
            }
        }
    }
    let Some(assets) = assets else { return };
    let Some(shot) = a.shots.get(a.at) else { return };
    let Some(set) = a.set else {
        a.set = Some(pose(&mut commands, &mut meshes, &mut paints, &assets, &shot.past, a.pictures[a.at].clone(), a.at));
        a.seen = (0, 0.0);
        return;
    };
    a.seen = (a.seen.0 + 1, a.seen.1 + dt);
    let long = if a.at == 0 { FIRST } else { LOOKS };
    if a.seen.0 >= long.0 && a.seen.1 >= long.1 {
        commands.entity(set).despawn();
        a.set = None;
        a.age[a.at] = 0.0;
        a.at += 1;
    }
}

/// The set of one picture.
fn pose(commands: &mut Commands, meshes: &mut Assets<Mesh>, paints: &mut Assets<StandardMaterial>, assets: &crate::enemies::EnemyAssets, past: &Past, onto: Handle<Image>, nth: usize) -> Entity {
    let world = past.to.unwrap_or(PlanetKind::Moon);
    let layer = RenderLayers::layer(BOOTH);
    let def = world.def();
    let v = Vec3::new;
    let set = commands.spawn((OnSet(BOOTH), Transform::from_translation(STAGE), Visibility::default())).id();
    let plain = paints.add(StandardMaterial { perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
    let lamp = paints.add(StandardMaterial { unlit: true, ..default() });
    let (ground, sky) = backdrop(world, nth as u32);
    commands.spawn((Mesh3d(meshes.add(ground.build())), MeshMaterial3d(plain), ChildOf(set)));
    commands.spawn((Mesh3d(meshes.add(sky.build())), MeshMaterial3d(lamp), bevy::light::NotShadowCaster, ChildOf(set)));
    // him: all arms and legs, and not looking where he is going but at us
    let run = crate::config::PLAYER_RUN_SPEED;
    let (drive, still, face) = if past.home {
        (Drive::default(), Still { phase: Some(0.1), ..default() }, Face::Glee)
    } else {
        (Drive { vel: Vec2::new(0.0, run * 1.2), fear: 0.8, ..default() }, Still { phase: Some([0.10, 0.42, 0.30][nth % 3]), ..default() }, if past.got_by.is_some() { Face::Fear } else { Face::Open })
    };
    let side = if nth % 2 == 0 { 1.0f32 } else { -1.0 };
    let at = if past.home { v(0.0, 0.85, 0.75) } else { v(-0.46 * side, 0.88, 0.95) };
    let arms = past.weapons.first().map(|w| vec![w.0]).unwrap_or_default();
    let him = commands
        .spawn((Puppet { drive, still: Some(still), face: Some(face), arms, ..default() }, Transform::from_translation(at).with_rotation(turn_y(180.0 - 9.0 * side) * turn_x(-3.0)), Visibility::default(), ChildOf(set)))
        .id();
    milo::build(commands, him, meshes, paints, past.suit.look_in(past.worn), milo::Beam::Off);
    // and whoever it was
    if let Some(who) = past.got_by.filter(|_| !past.home) {
        let (mesh, body, tall, back) = match who {
            Who::Enemy(k) => (assets.meshes.get(&k), Body::Crowd(k), 2.0, -0.55),
            Who::Boss(b) => (assets.boss_meshes.get(&b), Body::Boss(b), if b.def().is_stage_boss { 4.4 } else { 3.1 }, if b.def().is_stage_boss { -2.4 } else { -1.5 }),
        };
        if let Some(mesh) = mesh {
            let k = tall / 1.25;
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(assets.horde_mat.clone()),
                horde::posing(body, 0.92, nth as u32 * 29 + 11),
                Transform::from_translation(v(0.62 * side, body.stands() * k, back)).with_rotation(Quat::from_rotation_y(PI - 0.30 * side)).with_scale(Vec3::splat(k)),
                ChildOf(set),
            ));
        }
    }
    // a flash at the lens, and what light there was
    let sun = Transform::default().looking_to(v(0.34 * side, -0.52, -1.0), Vec3::Y);
    commands.spawn((DirectionalLight { color: Color::srgb(1.0, 0.97, 0.90), illuminance: 6_400.0, shadows_enabled: false, ..default() }, layer.clone(), sun, ChildOf(set)));
    let look = OwnLook { exposure: 0.05, px: crate::config::TOON_INK_PX * 1.3, fade: (60.0, 90.0), rim: Some((v(-0.5 * side, 0.6, -0.6), 0.55, def.sun)), ..OwnLook::of(world) };
    let eye = v(0.10 * side, if past.home { 1.05 } else { 0.62 }, 4.15);
    let aim = v(0.08 * side, if past.home { 0.98 } else { 1.12 }, 0.0);
    commands.spawn((
        Camera3d::default(),
        Camera { order: -4, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
        RenderTarget::Image(onto.into()),
        Hdr,
        Tonemapping::AcesFitted,
        Projection::from(PerspectiveProjection { fov: 38.0f32.to_radians(), near: 0.1, far: 80.0, ..default() }),
        crate::toon::camera_bundle(),
        layer,
        AmbientLight { color: Color::srgb(0.80, 0.83, 1.0), brightness: 1_500.0, ..default() },
        look,
        // (nobody held it straight)
        Transform::from_translation(eye).looking_at(aim, Quat::from_rotation_z(0.075 * side) * Vec3::Y),
        ChildOf(set),
    ));
    set
}

fn hex(c: u32) -> Color {
    Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Where it was: the ground, and what is behind it. What is lit, and what is light.
fn backdrop(world: PlanetKind, seed: u32) -> (crate::meshkit::MeshData, crate::meshkit::MeshData) {
    use crate::meshkit::{at, mix, tone, MeshData};
    let v = Vec3::new;
    let (paint, tones) = (world.paint(), world.ground_paint().tones);
    let mut dice = Dice::new(900 + seed * 37 + world as u32);
    let (mut ground, mut sky) = (MeshData::new(), MeshData::new());
    // a small round world, in the four tones it is painted with
    let r = 15.0;
    let k = ground.mark();
    ground.add_sphere(r, 5, at(v(0.0, -r, -2.0)), hex(tones[2].0));
    let blots: Vec<(Vec3, f32, usize)> = (0..26).map(|i| (v(dice.range(-0.9, 0.9), 1.0, dice.range(-0.9, 0.5)).normalize(), dice.range(0.03, 0.12), [1, 3, 3, 0][i % 4])).collect();
    ground.paint_since(k, |p, _, c| {
        let d = (p - v(0.0, -r, -2.0)).normalize();
        blots.iter().find(|(m, size, _)| d.angle_between(*m) < *size * (1.0 + 0.25 * (d.x * 31.0 + d.z * 17.0).sin())).map_or(c, |b| { let l = hex(tones[b.2].0).to_linear(); v(l.red, l.green, l.blue) })
    });
    let on = |x: f32, z: f32| v(x, (r * r - x * x - (z + 2.0) * (z + 2.0)).max(0.0).sqrt() - r, z);
    let stone = |m: &mut MeshData, p: Vec3, size: Vec3, c: u32| m.add_pillow(size, 3.2, 2, at(p).with_rotation(Quat::from_rotation_y(p.x * 3.0)), hex(c));
    for _ in 0..11 {
        let (x, z) = (dice.range(-4.5, 4.5), dice.range(-6.0, -1.2));
        let s = dice.range(0.10, 0.34);
        stone(&mut ground, on(x, z), v(s, s * 0.7, s * 0.8), if world == PlanetKind::Mars { 0xC87850 } else { tones[3].0 });
    }
    // the sky: a sheet behind everything, from the dark down to what lies on the horizon
    let (dark, low) = (hex(paint.ink), hex(if world == PlanetKind::DarkMoon { paint.air_dusk } else { paint.air_low }));
    let far = -13.0;
    let day = paint.veil.max(0.10);
    let k = sky.mark();
    sky.add_patch(24, 20, |a, b| v((a - 0.5) * 34.0, -7.0 + b * 22.0, far), Transform::IDENTITY, Color::WHITE);
    let cloud: Vec<(Vec2, f32, u32)> = (0..5).map(|i| (Vec2::new(dice.range(-7.0, 7.0), dice.range(1.5, 9.0)), dice.range(1.2, 3.0), paint.nebula[i % 3].0)).collect();
    sky.paint_since(k, |p, _, _| {
        let up = ((p.y + 3.2) / 6.4).clamp(0.0, 1.0);
        // (in steps, as the real one is)
        let up = (up * 6.0).floor() / 6.0;
        let mut c = mix(mix(low, hex(paint.air_day), 0.35), dark, (up * (1.35 - day * 0.55)).clamp(0.0, 1.0));
        if let Some((_, _, neb)) = cloud.iter().find(|(m, s, _)| (p.truncate() - *m).length() < s * (1.0 + 0.3 * (p.x * 1.7).sin() * (p.y * 1.3).cos())) {
            c = mix(c, hex(*neb), 0.55);
        }
        let l = c.to_linear();
        v(l.red, l.green, l.blue)
    });
    let glow = |c: u32, k: f32| tone(hex(c), k);
    for _ in 0..((46.0 * paint.stars.0.clamp(0.3, 1.5)) as usize) {
        let s = dice.range(0.018, 0.055);
        let p = v(dice.range(-7.5, 7.5), dice.range(0.4, 9.5), far + 0.1);
        sky.add_ball(v(s, s, 0.01), 5, 3, at(p), glow(0xFFF6DA, 1.0));
    }
    // and what one knows it by
    match world {
        PlanetKind::Moon | PlanetKind::Camp => {
            let c = v(-3.1, 3.5, far + 0.6);
            sky.add_ball(v(1.05, 1.05, 0.05), 28, 3, at(c), glow(0x4FA3E8, 1.0));
            for (x, y, s) in [(-0.35, 0.30, 0.42), (0.38, -0.12, 0.34), (-0.12, -0.52, 0.26), (0.30, 0.55, 0.20)] {
                sky.add_ball(v(s, s * 0.72, 0.02), 12, 3, at(c + v(x, y, 0.06)), glow(0x7DD69A, 1.0));
            }
        }
        PlanetKind::Mars => {
            for (x, wide, high) in [(-4.4, 1.5, 2.3), (3.6, 1.9, 1.7), (5.6, 1.0, 2.6)] {
                for i in 0..4 {
                    let f = 1.0 - i as f32 * 0.10;
                    ground.add_pillow(v(wide * f, high * 0.14, 1.0 * f), 6.0, 2, at(on(x, -8.0) + Vec3::Y * (high * (0.12 + 0.25 * i as f32))), hex([0xB4623F, 0xD08A5A, 0xA85638, 0xDB9A68][i]));
                }
            }
        }
        PlanetKind::DarkMoon => {
            let c = v(2.9, 4.4, far + 0.4);
            sky.add_ball(v(1.22, 1.22, 0.02), 30, 3, at(c), glow(0xFFD9F4, 1.6));
            sky.add_ball(v(1.0, 1.0, 0.04), 30, 3, at(c + Vec3::Z * 0.05), glow(0x0A0614, 1.0));
            for (x, z, s) in [(-3.0, -3.4, 0.9), (-2.2, -4.6, 0.6), (3.4, -4.2, 1.2), (2.3, -5.4, 0.7)] {
                let f = on(x, z);
                ground.add_tube(&[f, f + Vec3::Y * s], &[0.12 * s, 0.09 * s], 8, Transform::IDENTITY, hex(0xE8DCF4));
                sky.add_lathe(&[(0.0, 0.42 * s), (0.30 * s, 0.34 * s), (0.50 * s, 0.10 * s), (0.44 * s, 0.0), (0.0, 0.05 * s)], 14, at(f + Vec3::Y * s * 0.86), glow(0x55E0C8, 1.1));
            }
        }
        PlanetKind::Brrrr9 => {
            for (x, z, s) in [(-3.6, -4.4, 1.7), (-2.7, -5.2, 1.1), (3.3, -4.6, 1.5), (4.3, -5.6, 2.2)] {
                ground.add_cone(0.30 * s, 1.7 * s, 6, at(on(x, z) + Vec3::Y * 0.8 * s), hex(0xCFEBFA));
            }
        }
        PlanetKind::Home => {
            for i in 0..13 {
                let x = -5.4 + i as f32 * 0.9;
                ground.add_box(v(0.52, 1.5, 0.08), at(on(x, -5.6) + Vec3::Y * 0.75), hex(0xF4EFE2));
            }
            ground.add_box(v(11.5, 0.16, 0.10), at(on(0.0, -5.7) + Vec3::Y * 0.8), hex(0xDDD6C6));
        }
        PlanetKind::Pebble => {
            for (x, z, s) in [(-3.3, -4.0, 1.1), (3.5, -4.8, 1.4), (-4.6, -5.4, 0.8)] {
                let f = on(x, z);
                ground.add_tube(&[f, f + Vec3::Y * 1.5 * s], &[0.05, 0.04], 6, Transform::IDENTITY, hex(0xF4F0E6));
                ground.add_tri(f + v(0.0, 1.5 * s, 0.0), f + v(0.7 * s, 1.27 * s, 0.0), f + v(0.0, 1.05 * s, 0.0), Transform::IDENTITY, hex(0xF0604A));
            }
        }
    }
    (ground, sky)
}

/// Whatever it was, it can be written down and does not run off the card.
pub fn self_check() -> Result<(), String> {
    let run = |who: Option<Who>, home: bool| Past { got_by: who, home, to: Some(PlanetKind::Brrrr9), secs: 754.0, bonks: 123_456, ..default() };
    for who in Who::all().map(Some).chain([None]) {
        for home in [false, true] {
            let p = run(who, home);
            for line in words(&p, Some(&p)) {
                let missing = crate::ui::typeface::missing(&line);
                if !missing.is_empty() {
                    return Err(format!("a photograph at the camp: nobody can write {missing:?} in \"{line}\""));
                }
                if stock::length(&line, Hand::Milo, 9.0, 1.25, 0.9) > 90.0 / 0.52 {
                    return Err(format!("a photograph at the camp: \"{line}\" is too long to be read on it"));
                }
            }
        }
    }
    Ok(())
}
