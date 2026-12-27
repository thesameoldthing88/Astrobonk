//! The horde's contact sheets (`--dev --gallery horde,...`, see `gallery.rs`).
//!
//! | sheet | what is on it |
//! |---|---|
//! | `horde` `horde-side` `horde-back` | all twenty-three, front three-quarter / side / back: the seven new neighbours behind |
//! | `horde-cut` | the same as black paper: can you still tell who is who? |
//! | `horde-dark` | the same after the sun has gone: only what glows |
//! | `horde-far` | their coarse meshes, much closer than anybody will ever see them |
//! | `horde-elites` | the first sixteen as elites, one light each |
//! | `horde-lights:A` `horde-lights-dark:A` | A in every light an elite can wear: plain gold, then `Affix::ALL` |
//! | `horde-dead` `horde-stun` | knocked dead and tumbling / seeing stars |
//! | `horde-struck` `horde-cold` | what lightning and cold leave on them (`marks`) |
//! | `horde-boss` `horde-boss-back` `horde-boss-dead` `horde-boss-cut` | the bosses |
//! | `horde-fight:NAME/1` `horde-fight-dark:...` | six moments of a boss's fight, from in front and from the side (the next six are `/2`) |
//! | `horde-moment:NAME/7` | the seventh of those moments by itself, large, from three sides |
//! | `horde-judge` | the Judge, from standing up to right over you, and bent to his light: from the front and the side |
//! | `horde-beads` `horde-worm` | what the Craterpillar is strung from, and strung together |
//! | `horde:A+B+C` `horde-elites:A+B+C` | those kinds, large, from the front, the side and the back |
//! | `horde-run:A+B` | eight moments of a run |
//! | `horde-bite:A+B` | eight moments of an attack (a wind-up for the ones that shoot) |
//! | `horde-moods:A+B` | their faces: at rest, winding up, about to, biting, hit, stunned, dead |
//! | `horde-gnome` | the six ways in which a gnome may be found standing, and the day getting to him from the feet up |
//! | `horde-many:A` | eighteen of the same kind: do they look like eighteen people? |

use super::*;
use crate::gallery::{Lens, OnSheet, STAGE};
use std::f32::consts::{PI, TAU};

/// Who is meant by `A+B` (nobody named: the whole crowd).
fn cast(names: &str) -> Vec<Body> {
    let all = Body::all();
    let say = |b: &Body| match b {
        Body::Crowd(k) => format!("{k:?}"),
        Body::Boss(k) => format!("{k:?}"),
        Body::Bead(i) => format!("Bead{i}"),
    };
    if names.is_empty() {
        return EnemyKind::ALL.into_iter().map(Body::Crowd).collect();
    }
    names
        .split('+')
        .filter_map(|n| all.iter().find(|b| say(b).to_lowercase() == n.to_lowercase()).or_else(|| all.iter().find(|b| say(b).to_lowercase().starts_with(&n.to_lowercase()))))
        .copied()
        .collect()
}

fn scale_of(b: Body) -> f32 {
    match b {
        Body::Crowd(k) => k.def().scale,
        Body::Boss(k) => k.def().scale,
        Body::Bead(_) => BossKind::Craterpillar.def().scale * 0.8,
    }
}

fn hovers(b: Body) -> bool {
    matches!(b, Body::Crowd(k) if k.def().hover > 0.0)
}

struct Exhibit {
    body: Body,
    at: Vec3,
    turn: f32,
    scale: f32,
    tilt: Quat,
    tag: MeshTag,
    elite: bool,
}

/// Put a sheet's exhibits on the stage and say how to look at them.
pub fn hang(name: &str, commands: &mut Commands) -> Lens {
    let (kind, arg) = name.split_once(':').unwrap_or((name, ""));
    let who = cast(arg);
    let mut show: Vec<Exhibit> = Vec::new();
    // what the simulation adds to a body's height, and the shader takes away again
    let bob = |b: Body, act: &Act| {
        let g = (act.phase * TAU).sin();
        let go = (act.go * 5.0).round() / 5.0;
        match row_of(b).hop {
            Hop::Crowd => (1.0 - g.abs()) * 0.20 * go,
            Hop::Bound => (g * 2.0).sin().max(0.0) * 0.55 * go,
            Hop::Stomp => (1.0 - g.abs()) * 0.12 * go,
            Hop::Air | Hop::Still => 0.0,
        }
    };
    let mut put = |body: Body, x: f32, z: f32, turn: f32, scale: f32, act: Act| {
        // (a judge has no seed: he stoops, unless it is his stoop that is on show)
        let stoops = matches!(body, Body::Boss(BossKind::Anubot)) && kind != "horde-judge";
        let act = if stoops { Act { seed: 0, bow: acting::STOOP, ..act } } else { acting::at_rest(body, act) };
        let float = scale * if hovers(body) { 0.3 } else { bob(body, &act) };
        let at = STAGE + Vec3::new(x, crate::milo::GROUND + body.stands() * scale + float, z);
        show.push(Exhibit { body, at, turn, scale, tilt: Quat::IDENTITY, tag: act.tag(), elite: act.aura > 0 });
    };
    let seeded = |i: usize| Act { seed: (i as u32 * 29 + 11) & 127, ..default() };
    let quarter = 0.55;
    let lens = |width: f32, pitch: f32, up: f32| Lens { aim: STAGE + Vec3::Y * up, yaw: 0.0, pitch, width, fov: 24.0 };
    let lens = match kind {
        "horde-run" | "horde-bite" => {
            let rows = who.len();
            for (r, b) in who.into_iter().enumerate() {
                for i in 0..8 {
                    let f = i as f32 / 8.0;
                    let mut act = Act { seed: 11, ..default() };
                    if kind == "horde-run" {
                        let go = match b {
                            Body::Crowd(k) => (k.def().speed / 6.0).clamp(0.4, 1.4),
                            _ => 0.6,
                        };
                        // one stride, however many of them the phase holds
                        let steps = (Row::from(row_of(b)).gait.x / scale_of(b)).round().max(1.0);
                        (act.phase, act.go) = (f / steps, go);
                    } else if shoots(b) && i < 5 {
                        act.heat = (i as f32 + 1.0) / 5.0;
                    } else if shoots(b) {
                        act.bite = [0.40, 0.62, 0.85][i - 5];
                    } else {
                        act.bite = [0.0, 0.12, 0.26, 0.38, 0.44, 0.52, 0.70, 0.90][i];
                    }
                    let (x, z) = ((i as f32 - 3.5) * 1.9, (r as f32 - (rows as f32 - 1.0) * 0.5) * 3.6);
                    put(b, x, z, if kind == "horde-run" { PI * 0.5 - 0.5 } else { PI * 0.5 - 0.35 }, 1.0, act);
                }
            }
            Lens { fov: 10.0, ..lens(16.2, 0.45, 0.1) }
        }
        "horde-moods" => {
            let rows = who.len();
            for (r, b) in who.into_iter().enumerate() {
                let rest = seeded(r);
                let acts = [
                    rest,
                    Act { heat: 0.35, ..rest },
                    Act { heat: 1.0, ..rest },
                    Act { bite: 0.32, ..rest },
                    Act { bite: 0.44, ..rest },
                    Act { hit: 3, ..rest },
                    Act { fate: Fate::Stunned, ..rest },
                    Act { fate: Fate::Dead, ..rest },
                ];
                for (i, act) in acts.into_iter().enumerate() {
                    put(b, (i as f32 - 3.5) * 2.2, (r as f32 - (rows as f32 - 1.0) * 0.5) * 6.2, 0.25, 1.0, act);
                }
            }
            Lens { fov: 10.0, ..lens(18.4, 0.32, 0.1) }
        }
        "horde-many" => {
            for i in 0..18 {
                let (c, r) = (i % 6, i / 6);
                put(who[i % who.len()], (c as f32 - 2.5) * 1.7 + r as f32 % 2.0 * 0.85, (r as f32 - 1.0) * 2.9, 0.35, 1.0, Act { go: 0.6, phase: i as f32 * 0.37 % 1.0, seed: (i as u32 * 37 + 5) & 127, ..default() });
            }
            Lens { fov: 10.0, ..lens(11.5, 0.40, 0.1) }
        }
        "horde-lights" | "horde-lights-dark" => {
            for i in 0..9 {
                let (c, r) = (i % 5, i / 5);
                let b = who[i % who.len()];
                put(b, (c as f32 - 2.0) * 2.5 + r as f32 * 1.25, (r as f32 - 0.5) * 3.6, quarter, scale_of(b).powf(0.4) * 1.25, Act { aura: 1 + i as u32, ..seeded(i) });
            }
            lens(13.0, 0.30, 0.1)
        }
        "horde" | "horde-elites" if !arg.is_empty() => {
            let n = who.len();
            for (c, b) in who.into_iter().enumerate() {
                let aura = if kind == "horde-elites" { 1 + c as u32 % 9 } else { 0 };
                for (r, turn) in [quarter, PI * 0.5, PI - 0.5].into_iter().enumerate() {
                    let (x, z) = ((c as f32 - (n as f32 - 1.0) * 0.5) * 2.3, (r as f32 - 1.0) * -3.6);
                    // (somebody alone has the stage: side by side and close up)
                    let (x, z) = if n == 1 { ((r as f32 - 1.0) * 1.9, 0.0) } else { (x, z) };
                    put(b, x, z, turn, 1.0, Act { aura, ..seeded(c) });
                }
            }
            let l = lens(if n == 1 { 5.8 } else { (n as f32 * 2.3 + 0.4).max(9.6) }, 0.42, 0.1);
            Lens { fov: 10.0, ..l }
        }
        "horde-boss" | "horde-boss-back" | "horde-boss-dead" | "horde-boss-cut" | "horde-boss-ice" => {
            // (the small ones in front, by their worlds; the big ones behind them)
            use BossKind::*;
            for (r, row) in [[CraterpillarJr, RoverGoneWrong, WelcomeCommittee, Prospector9, PartyLine, Ballerina].as_slice(), &[Craterpillar, Anubot, HollowCosmonaut]].into_iter().map(|row| if kind == "horde-boss-ice" { &[TheGoalie, TheSnowman, TheResurfacer][..] } else { row }).enumerate() {
                for (i, b) in row.iter().enumerate() {
                    let x = (i as f32 - (row.len() as f32 - 1.0) * 0.5) * [5.4, 9.5][r];
                    let fate = if kind == "horde-boss-dead" { Fate::Dead } else { Fate::Alive };
                    let seed = if crate::bosses::rig::has(*b) { 0 } else { seeded(i).seed };
                    put(Body::Boss(*b), x, if kind == "horde-boss-ice" { [2.0, -400.0][r] } else { [4.0, -22.0][r] }, if kind == "horde-boss-back" { PI - 0.5 } else { 0.5 }, b.def().scale, Act { fate, seed, ..default() });
                }
            }
            Lens { fov: 12.0, ..lens(38.0, 0.40, 5.0) }
        }
        // whoever is put together out of pieces, on his marks
        "horde-fight" | "horde-fight-dark" | "horde-moment" | "horde-moment-dark" => {
            let (name, page) = arg.split_once('/').unwrap_or((arg, "1"));
            let Some(Body::Boss(boss)) = cast(name).first().copied() else { return lens(8.0, 0.2, 1.0) };
            let page = page.parse::<usize>().unwrap_or(1).max(1) - 1;
            let pieces = crate::horde::figures::pieces(boss);
            let (size, big) = (boss.def().scale, if boss == BossKind::HollowCosmonaut { 1.0 } else { 0.72 });
            let mut stand = |f: &crate::bosses::Fight, n: usize, foot: Vec3, turn: f32| {
                let figure = crate::bosses::rig::posed(boss, f, 1.3 + n as f32 * 0.21, Vec3::new(1.5, 0.9, -8.0));
                let act = Act { heat: crate::bosses::wound(boss, f), phase: n as f32 * 0.17, ..default() };
                let stand = Transform::from_translation(STAGE + foot + Vec3::Y * crate::milo::GROUND).with_rotation(Quat::from_rotation_y(PI - turn));
                for (i, (mesh, x)) in pieces.iter().zip(figure.pieces.iter().copied()).enumerate() {
                    let mesh = figure.cloth.as_ref().filter(|_| i > 0).map_or_else(|| mesh.clone(), |cloth| crate::bosses::rig::bent(mesh, size, cloth, i));
                    let tf = stand * x.at.with_scale(x.at.scale * size);
                    commands.queue(move |w: &mut World| {
                        let mat = w.resource::<crate::enemies::EnemyAssets>().horde_mat.clone();
                        let mesh = w.resource_mut::<Assets<Mesh>>().add(mesh);
                        w.spawn((OnSheet, Mesh3d(mesh), MeshMaterial3d(mat), MeshTag(crate::bosses::rig::said(act.tag().0, &x)), tf));
                    });
                }
            };
            let moments = crate::bosses::rig::moments(boss);
            if kind.starts_with("horde-moment") {
                for (c, turn) in [0.0, 0.8, PI * 0.5 + 0.3].into_iter().enumerate() {
                    stand(&moments[page.min(moments.len() - 1)], page, Vec3::new((c as f32 - 1.0) * 6.4 * big, 0.0, 0.0), turn);
                }
                Lens { fov: 14.0, ..lens(19.5 * big, 0.16, 4.0 * big) }
            } else {
                for (n, f) in moments.iter().enumerate().skip(page * 6).take(6) {
                    for (r, turn) in [0.55, PI * 0.5].into_iter().enumerate() {
                        stand(f, n, Vec3::new((n % 6) as f32 - 2.5, 0.0, [0.85, -1.70][r]) * 9.4 * big, turn);
                    }
                }
                Lens { fov: 10.0, ..lens(58.0 * big, 0.36, 3.6 * big) }
            }
        }
        "horde-gnome" => {
            let him = Body::Crowd(EnemyKind::Tidewalker);
            let stone = [(0, 4), (0, 8), (0, 12), (2, 15), (4, 15), (5, 15)];
            for (i, (pose, much)) in (0..6).map(|p| (p, 0)).chain(stone).enumerate() {
                let (c, r) = (i % 6, i / 6);
                let turn = if pose == 5 { 0.12 } else { 0.42 };
                put(him, (c as f32 - 2.5) * 2.15, 1.7 - 4.4 * r as f32, turn, 1.0, Act { word: Some(pose + 8 * much), ..default() });
            }
            Lens { fov: 12.0, ..lens(14.2, 0.36, 0.55) }
        }
        "horde-judge" => {
            for (r, turn) in [0.35, PI * 0.5].into_iter().enumerate() {
                for (c, (bow, heat)) in [(0.0, 0.0), (acting::STOOP, 0.0), (1.0, 0.0), (0.35, 1.0), (bosses::LAMP_BOW, 1.0)].into_iter().enumerate() {
                    let act = Act { bow, heat, ..default() };
                    put(Body::Boss(BossKind::Anubot), (c as f32 - 2.0) * 3.0, (r as f32 - 0.5) * -4.4, turn, 1.0, act);
                }
            }
            lens(17.0, 0.30, 0.0)
        }
        "horde-beads" => {
            for i in 0..BEADS {
                let (c, r) = (i % 6, i / 6);
                put(Body::Bead(i), (c as f32 - 2.5) * 1.6, (r as f32 - 0.5) * 2.6, 0.5 + if i % 2 == 0 { -1.3 } else { 1.1 }, 1.0, seeded(i));
            }
            lens(10.6, 0.40, 0.0)
        }
        // the whole of it, strung out as the simulation strings it (bosses::craterpillar_update)
        "horde-worm" => {
            let big = BossKind::Craterpillar.def().scale;
            put(Body::Boss(BossKind::Craterpillar), -5.0, 1.6, 0.9, big, seeded(3));
            for i in 0..BEADS {
                let k = big * (0.85 - 0.03 * i as f32);
                let (x, a) = (i as f32 * 1.1, i as f32 * 0.8);
                show.push(Exhibit {
                    body: Body::Bead(i),
                    at: STAGE + Vec3::new(-4.7 + x * 0.93, crate::milo::GROUND + k * (0.6 - 0.40 * a.sin()), 1.4 - x * 0.45 + (x * 0.4).sin()),
                    turn: 1.1 + 0.3 * (x * 0.4).cos(),
                    scale: k,
                    tilt: Quat::IDENTITY,
                    tag: Act { phase: 1.0 - 0.13 * i as f32, go: 0.6, seed: i as u32 * 5 + 3, ..default() }.tag(),
                    elite: false,
                });
            }
            Lens { aim: STAGE + Vec3::new(-1.6, 1.7, 0.0), ..lens(24.0, 0.34, 1.4) }
        }
        _ => {
            let turn = match kind {
                "horde-side" => PI * 0.5,
                "horde-back" => PI - 0.5,
                // a cut-out is judged from where it shows most
                "horde-cut" => 1.0,
                _ => quarter,
            };
            // (an elite is one of the first sixteen: the rest have something to say where its light is)
            let who = if kind == "horde-elites" { who.into_iter().take(16).collect() } else { who };
            for (i, b) in who.into_iter().enumerate() {
                // eight to a row, and the tall ones at the back
                let (c, r) = (i % 8, (i / 8 + 1) % 3);
                // (whiskers on the one and a hose on the other: they want elbow room)
                let x = if r == 0 { [-6.9, -4.8, -2.85, 0.35, 2.7, 4.7, 6.75, 8.7][c] } else { (c as f32 - 3.5) * 2.0 };
                let z = (r as f32 - 1.0) * 4.9 - if r == 0 { 0.7 } else { 0.0 };
                let mut act = seeded(i);
                match kind {
                    "horde-elites" => (act.aura, act.seed) = (1 + i as u32 % 9, i as u32 & 7),
                    "horde-dead" => act.fate = Fate::Dead,
                    "horde-stun" => act.fate = Fate::Stunned,
                    _ => {}
                }
                let elite = if kind == "horde-elites" { 1.25 } else { 1.0 };
                // (sizes evened out a little, or the Beacon Tick is a dot beside the Bruiser)
                put(b, x, z, turn, scale_of(b).powf(0.4) * elite, act);
            }
            Lens { fov: 10.0, ..lens(17.4, 0.50, 0.35) }
        }
    };
    if kind == "horde-dead" {
        for (i, e) in show.iter_mut().enumerate() {
            let a = i as f32 * 1.9;
            e.tilt = Quat::from_euler(EulerRot::XYZ, 0.9 + 0.5 * a.sin(), a * 0.7, 0.8 * a.cos());
            e.at.y += 0.5;
        }
    }
    let (cut, dark, far) = (kind.ends_with("-cut"), kind.ends_with("-dark"), kind == "horde-far");
    let (struck, cold) = (kind == "horde-struck", kind == "horde-cold");
    commands.queue(move |w: &mut World| {
        light(w, dark);
        let mat = w.resource_mut::<Assets<HordeMat>>().add(match () {
            _ if cut => cutout_material(),
            _ if struck => struck_material(),
            _ if cold => cold_material(),
            _ => material(),
        });
        let edge = w.resource_mut::<Assets<HordeMat>>().add(edge_material());
        for e in show {
            let mesh = w.resource_mut::<Assets<Mesh>>().add(if far { e.body.coarse_mesh() } else { e.body.mesh() });
            let tf = Transform::from_translation(e.at).with_rotation(Quat::from_rotation_y(PI - e.turn) * e.tilt).with_scale(Vec3::splat(e.scale));
            if e.elite {
                let light = w.resource_mut::<Assets<Mesh>>().add(e.body.edge_mesh());
                w.spawn((OnSheet, Mesh3d(light), MeshMaterial3d(edge.clone()), e.tag.clone(), tf));
            }
            w.spawn((OnSheet, Mesh3d(mesh), MeshMaterial3d(mat.clone()), e.tag, tf));
        }
    });
    lens
}

fn row_of(b: Body) -> Manner {
    match b {
        Body::Crowd(k) => cast::manner(k),
        Body::Boss(k) => bosses::manner(k),
        Body::Bead(_) => bosses::bead_manner(),
    }
}

/// The ones whose attack is a shot.
fn shoots(b: Body) -> bool {
    use EnemyKind::*;
    matches!(b, Body::Crowd(Spitter | Ufo | Beamer | Lobber | BeamerPrime | Sunskimmer | ChorusNode | OrbiterWisp | Graviton | StaticHerald) | Body::Boss(_))
}

/// Day on the stage, or the dark side.
fn light(w: &mut World, dark: bool) {
    let day = crate::content::planets::PlanetKind::Moon.def().light;
    let k = if dark { 0.0 } else { 1.0 };
    w.resource_mut::<GlobalAmbientLight>().brightness = if dark { day.ambient_day * 0.05 } else { day.ambient_day };
    let mut suns = w.query_filtered::<&mut DirectionalLight, With<crate::daynight::SunLight>>();
    for mut s in suns.iter_mut(w) {
        s.illuminance = day.sun_lux * k;
    }
}
