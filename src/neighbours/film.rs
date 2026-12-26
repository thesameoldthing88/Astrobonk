//! A film of each of them doing what it does to a man who does something about it
//! (`--dev --autodrop --film doll|node|wisps|vacuum|gnome|librarian|pinata|escape`, `film.rs`; the
//! gnome wants `--warp night`, and an escape is a piñata that nobody breaks).

use super::*;
use crate::content::weapons::WeaponKind;
use crate::film::{cue, Reel};
use crate::messages::HitBy;
use crate::pickups::{toss_pickup, PickupAssets, PickupKind};
use crate::player::CamRig;
use crate::run::scaling::Scaling;
use crate::run::RunPhase;

/// The scene, from which second on, and for how long.
const SCENES: [(&str, f32, f32); 8] = [
    ("doll", 0.5, 7.8),
    ("node", 0.6, 8.6),
    ("wisps", 1.0, 9.6),
    ("vacuum", 0.8, 7.6),
    ("gnome", 0.4, 17.6),
    ("librarian", 0.6, 7.4),
    ("pinata", 0.6, 8.4),
    ("escape", 8.4, 7.4),
];

pub fn length(scene: &str) -> Option<(f32, f32)> {
    SCENES.iter().find(|s| s.0 == scene).map(|s| (s.1, s.2))
}

/// What the man in it does: which way he goes (degrees from straight ahead; none: he stands).
fn walks(scene: &str, t: f32) -> Option<f32> {
    match scene {
        // they are coming, both of them; and then there are four
        "doll" if (2.8..3.3).contains(&t) => Some(178.0),
        // he goes and has a look at what is on the display
        "node" if (2.6..3.5).contains(&t) => Some(8.0),
        // he has had enough of standing in a cage
        "wisps" if (4.8..9.6).contains(&t) => Some(0.0),
        // away, once he has noticed; not soon enough
        "vacuum" if (2.7..3.5).contains(&t) => Some(180.0),
        "librarian" if (4.4..5.2).contains(&t) => Some(-80.0),
        "pinata" | "escape" if t > 1.3 => Some(0.0),
        _ => None,
    }
}

/// ...and which way he looks.
fn looks(scene: &str, t: f32) -> f32 {
    let turn = |from: f32, to: f32, at: f32, secs: f32| from + (to - from) * smooth(((t - at) / secs).clamp(0.0, 1.0));
    match scene {
        // There is one on the horizon. (He looks behind him.) There is another one. He cannot look
        // at both of them; and in the end he looks at the wrong one, until he has to (`stage`)
        "gnome" => match t {
            t if t < 4.2 => turn(0.0, 172.0, 1.6, 0.45),
            t if t < 6.6 => turn(172.0, 0.0, 4.2, 0.40),
            t if t < 9.0 => turn(0.0, 172.0, 6.6, 0.40),
            t if t < 11.0 => turn(172.0, 0.0, 9.0, 0.40),
            _ => turn(0.0, 172.0, 11.0, 0.45),
        },
        "librarian" => turn(0.0, 16.0, 2.4, 1.2),
        _ => 0.0,
    }
}

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// The way in which there is least on the horizon: who comes over it has it to himself.
fn open_view(up: Vec3, ahead: Vec3, radius: f32, crowd: &[(Vec3, f32)]) -> Vec3 {
    let clutter = |way: Vec3| -> f32 {
        let near = crowd.iter().filter(|(at, _)| (2.0..48.0).contains(&sphere::arc_dist(up, *at, radius)));
        near.map(|(at, size)| size * (1.0 - flat(*at - up, up).angle_between(way) / 0.5).max(0.0)).sum()
    };
    let ways = (0..24).map(|i| Quat::from_axis_angle(up, i as f32 / 24.0 * TAU) * ahead);
    ways.min_by(|a, b| clutter(*a).total_cmp(&clutter(*b))).unwrap_or(ahead)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn stage(
    mut commands: Commands,
    mut reel: ResMut<Reel>,
    (assets, things): (Res<EnemyAssets>, Res<PickupAssets>),
    (planet, props): (Res<CurrentPlanet>, Res<PropColliders>),
    furniture: Query<&Transform, With<crate::interact::Interactable>>,
    run: Res<RunState>,
    phase: Res<RunPhase>,
    mut rig: ResMut<CamRig>,
    mut director: ResMut<enemies::Director>,
    mut night: ResMut<super::night::NightShift>,
    mut me: Query<(Entity, &mut Player, &mut PlayerState), With<LocalPlayer>>,
    mut cast: Query<(&mut Enemy, Option<&gnome::Gnome>, Option<&mut vacuum::Vacuum>, Option<&mut node::Node>, Option<&mut herald::Herald>, Option<&shroom::Shroom>, Option<&mut wisp::Orbiter>)>,
    extras: Query<(Entity, Has<crate::interact::Pot>), (With<Enemy>, Without<Player>)>,
    mut hits: MessageWriter<HitMsg>,
    (mut front, mut prey): (Local<Vec3>, Local<Option<Entity>>),
) {
    let Ok((me, mut p, mut ps)) = me.single_mut() else { return };
    if *phase != RunPhase::Playing {
        return;
    }
    // his own hands stay in his pockets, nobody else turns up, and he outlives it
    (ps.xp, ps.hp) = (-1.0e5, ps.stats.max_hp);
    ps.weapons.clear();
    director.spawn_bank = -50.0;
    night.hold();
    let (t, up) = (reel.t(), p.dir);
    let name = reel.scene().to_owned();
    let quiet = matches!(name.as_str(), "gnome" | "librarian");
    if *front == Vec3::ZERO {
        *front = flat(rig.forward, up);
        if quiet {
            let things = furniture.iter().map(|t| (t.translation.normalize_or(Vec3::Y), 3.0));
            let all: Vec<(Vec3, f32)> = props.0.iter().map(|c| (c.dir, c.radius)).chain(things).collect();
            *front = open_view(up, *front, planet.radius, &all);
        }
    }
    *front = flat(*front, up);
    let ahead = *front;
    // (it had him, and he comes to and looks who it was)
    let first = reel.cast().first().and_then(|id| cast.get(*id).ok());
    let whirls = name == "gnome" && first.is_some_and(|(_, g, ..)| g.is_some_and(|g| g.pose == gnome::FOUND_YOU && g.grip.is_none()));
    if !matches!(name.as_str(), "pinata" | "escape" | "wisps") && !whirls {
        rig.forward = Quat::from_axis_angle(up, looks(&name, t).to_radians()) * ahead;
        if walks(&name, t).is_none() {
            // (and his lamp is on his forehead)
            p.facing = turn_toward(p.facing, flat(rig.forward, up), up, 12.0 / crate::film::FPS);
        }
    }
    if quiet {
        for (id, pot) in &extras {
            if !reel.cast().contains(&id) && (!pot || name == "gnome") {
                commands.entity(id).try_despawn();
            }
        }
    }
    let sc = Scaling::for_run(&run, 1);
    let rng = &mut rand::thread_rng();
    let spot = |deg: f32, far: f32| sphere::offset_dir(up, Quat::from_axis_angle(up, -deg.to_radians()) * ahead, far, planet.radius);
    let mut put = |commands: &mut Commands, reel: &mut Reel, kind: EnemyKind, deg: f32, far: f32| -> Entity {
        let e = enemies::spawn_enemy_at(commands, &assets, &planet, kind, spot(deg, far), false, &sc, rng);
        reel.cast().push(e);
        e
    };
    let strike = |e: Entity, en: &Enemy, much: f32, hits: &mut MessageWriter<HitMsg>| {
        let way = flat(en.dir - up, up);
        hits.write(HitMsg { source: Some(me), target: e, amount: much, crit: false, knock: way * 7.0, by: HitBy::Weapon(WeaponKind::Wrench) });
    };
    match name.as_str() {
        "doll" => {
            if cue(&reel, 0.1) {
                put(&mut commands, &mut reel, EnemyKind::Splitshroom, 4.0, 7.4);
            }
            // (whoever hopped out of somebody is on nobody's list)
            for (at, size) in [(1.5, 0), (3.7, 1), (6.7, 2)] {
                if cue(&reel, at) {
                    for (id, _) in &extras {
                        if let Ok((e, .., Some(s), _)) = cast.get(id) {
                            if s.size == size {
                                strike(id, e, 1.0e6, &mut hits);
                            }
                        }
                    }
                }
            }
        }
        "node" => {
            if cue(&reel, 0.1) {
                put(&mut commands, &mut reel, EnemyKind::ChorusNode, 8.0, 10.0);
            }
            let first = reel.cast().first().copied();
            if let Some((id, Ok((e, _, _, Some(mut n), ..)))) = first.map(|id| (id, cast.get_mut(id))) {
                if cue(&reel, 0.4) {
                    (n.count, n.cd) = (7, 1.0);
                }
                // (nine new messages, and he has not listened to one of them)
                if cue(&reel, 7.3) {
                    strike(id, &e, 1.0e6, &mut hits);
                }
            }
        }
        "wisps" => {
            if cue(&reel, 0.1) {
                for deg in [-20.0, 105.0, 218.0] {
                    put(&mut commands, &mut reel, EnemyKind::OrbiterWisp, deg, 9.0);
                }
            }
            if cue(&reel, 0.2) {
                // (one after the other, and he has seen it twice before he does something about it)
                for (i, id) in reel.cast().clone().into_iter().enumerate() {
                    if let Ok((.., Some(mut o))) = cast.get_mut(id) {
                        o.cd = [1.9, 0.3, 3.3][i % 3];
                    }
                }
            }
        }
        "vacuum" => {
            if cue(&reel, 0.1) {
                const AWAY: f32 = 9.5;
                put(&mut commands, &mut reel, EnemyKind::Graviton, 0.0, AWAY);
                // (where things lie, as it sees them: so far out, so much to one side)
                let lies = |out: f32, side: f32| ((side * out).atan2(AWAY - out).to_degrees(), (AWAY - out).hypot(side * out));
                for (out, side) in [(5.4, -0.30), (6.4, 0.12), (4.4, 0.34), (7.4, -0.36)] {
                    let (deg, far) = lies(out, side);
                    put(&mut commands, &mut reel, if out < 5.0 { EnemyKind::Sprinter } else { EnemyKind::Shambler }, deg, far);
                }
                for i in 0..22 {
                    let kind = if i % 4 == 3 { PickupKind::Gold(2) } else { PickupKind::Xp(if i % 5 == 0 { 6.0 } else { 1.0 }) };
                    let (deg, far) = lies(3.0 + (i as f32 * 1.7) % 5.6, (i as f32 * 0.31) % 0.76 - 0.38);
                    toss_pickup(&mut commands, &things, &planet, spot(deg, far), kind, 0.2);
                }
                ps.stats.pickup_range = 0.05;
            }
            let first = reel.cast().first().copied();
            if let Some((id, Ok((mut e, _, Some(mut v), ..)))) = first.map(|id| (id, cast.get_mut(id))) {
                if cue(&reel, 0.2) {
                    (v.timer, v.aim) = (0.9, flat(up - e.dir, e.dir));
                }
                e.speed = 0.0;
                if cue(&reel, 6.4) {
                    ps.stats.pickup_range = 2.6;
                    strike(id, &e, 1.0e6, &mut hits);
                }
            }
        }
        "gnome" => {
            // (by the rules of the game, all of it: nobody helps them along)
            if cue(&reel, 0.1) {
                put(&mut commands, &mut reel, EnemyKind::Tidewalker, 6.0, 35.0);
                put(&mut commands, &mut reel, EnemyKind::Tidewalker, 166.0, 31.0);
            }
            if whirls {
                let first = reel.cast().first().copied();
                if let Some(Ok((e, ..))) = first.map(|id| cast.get(id)) {
                    let to = flat(e.dir - up, up);
                    rig.forward = turn_toward(rig.forward, to, up, 5.0 / crate::film::FPS);
                    p.facing = turn_toward(p.facing, to, up, 7.0 / crate::film::FPS);
                    *front = rig.forward;
                }
            }
        }
        "librarian" => {
            if cue(&reel, 0.1) {
                let id = put(&mut commands, &mut reel, EnemyKind::StaticHerald, -10.0, 9.0);
                commands.entity(id).entry::<herald::Herald>().and_modify(|mut h| h.cd = 1.4);
                put(&mut commands, &mut reel, EnemyKind::Bruiser, 27.0, 17.0);
                for (deg, far) in [(-34.0, 18.0), (6.0, 21.0), (38.0, 23.0)] {
                    put(&mut commands, &mut reel, EnemyKind::Shambler, deg, far);
                }
            }
        }
        _ => {
            if cue(&reel, 0.1) {
                put(&mut commands, &mut reel, EnemyKind::GlowsporeHorror, 0.0, 7.0);
                for (deg, far) in [(-18.0, 22.0), (14.0, 25.0), (3.0, 33.0), (-9.0, 38.0), (24.0, 36.0)] {
                    put(&mut commands, &mut reel, EnemyKind::Shambler, deg, far);
                }
            }
            let first = reel.cast().first().copied();
            if let Some((id, Ok((e, ..)))) = first.map(|id| (id, cast.get(id))) {
                // he keeps his eyes on it
                let to = flat(e.dir - up, up);
                rig.forward = turn_toward(rig.forward, to, up, 2.6 / crate::film::FPS);
                *front = rig.forward;
                let whole = e.max_hp;
                if t > 1.8 && (t * crate::film::FPS) as u32 % 9 == 0 {
                    let breaks = t > 7.0 && name == "pinata";
                    strike(id, e, whole * if breaks { 1.0 } else { 0.012 }, &mut hits);
                }
            }
        }
    }
    if name == "wisps" && t > 4.4 {
        // one of them has something at its back that it does not know of: at that one, and then he
        // has it
        let wall = |d: Vec3| {
            let on = flat(d - up, d);
            let behind = (2..10).find(|m| {
                let at = sphere::offset_dir(d, on, *m as f32, planet.radius);
                props.resolve(at, 0.0, 0.4, planet.radius).is_some() || planet.terrain.slope(at, planet.radius).dot(on) > ORBITER_HILL
            });
            behind.unwrap_or(20)
        };
        if prey.is_none_or(|id| cast.get(id).is_err()) && t < 7.0 {
            *prey = reel.cast().iter().filter_map(|id| cast.get(*id).ok().map(|c| (*id, wall(c.0.dir)))).min_by_key(|c| c.1).map(|c| c.0);
        }
        if let Some((id, Ok((e, .., Some(o))))) = prey.map(|id| (id, cast.get(id))) {
            rig.forward = turn_toward(rig.forward, flat(e.dir - up, up), up, 3.6 / crate::film::FPS);
            if o.dizzy > 0.0 && sphere::arc_dist(up, e.dir, planet.radius) < 3.4 {
                p.vel_t *= 0.5;
                if o.dizzy < ORBITER_DIZZY - 0.8 {
                    strike(id, e, 1.0e6, &mut hits);
                }
            }
        }
        *front = rig.forward;
    }
}

/// `--with wisp,tidewalker`: these are about as well, whatever it is that is being filmed. (What
/// does somebody four metres tall do in an eclipse?)
fn join_in(
    mut commands: Commands,
    reel: Res<Reel>,
    (assets, planet, run): (Res<EnemyAssets>, Res<CurrentPlanet>, Res<RunState>),
    rig: Res<CamRig>,
    me: Query<&Player, With<LocalPlayer>>,
    mut to_come: Local<Option<Vec<(usize, EnemyKind)>>>,
) {
    let Ok(p) = me.single() else { return };
    let to_come = to_come.get_or_insert_with(|| crate::bestiary::kinds_from_args("--with").into_iter().enumerate().collect());
    // (as the stretch that is kept begins, or he has bonked them before anybody saw them)
    if reel.t() < (reel.from() - 0.3).max(0.1) || to_come.is_empty() {
        return;
    }
    let (up, ahead) = (p.dir, flat(rig.forward, p.dir));
    let dark = crate::daynight::Sun::of(&run).is_night(up);
    let sc = Scaling::for_run(&run, 1);
    to_come.retain(|(i, kind)| {
        // (a gnome not before it is dark: the sun would make a stone of it)
        if *kind == EnemyKind::Tidewalker && !dark {
            return true;
        }
        let (deg, far) = [(-5.0f32, 12.5), (13.0, 10.5), (-19.0, 11.5), (24.0, 14.0), (4.0, 16.0)][i % 5];
        let at = sphere::offset_dir(up, Quat::from_axis_angle(up, -deg.to_radians()) * ahead, far, planet.radius);
        enemies::spawn_enemy_at(&mut commands, &assets, &planet, *kind, at, false, &sc, &mut rand::thread_rng());
        false
    });
}

fn stunt(
    (reel, rig, planet): (Res<Reel>, Res<CamRig>, Res<CurrentPlanet>),
    wisps: Query<(&Enemy, &wisp::Orbiter)>,
    mut q: Query<(&Player, &mut InputIntent), With<LocalPlayer>>,
    mut has_it: Local<bool>,
) {
    let Ok((p, mut i)) = q.single_mut() else { return };
    // (he stops for one that sees stars, lets it have them, and looks after it when it goes)
    *has_it |= wisps.iter().any(|(e, o)| o.dizzy > 0.0 && sphere::arc_dist(p.dir, e.dir, planet.radius) < 3.4);
    let way = walks(reel.scene(), reel.t()).filter(|_| !*has_it);
    i.wish = way.map_or(Vec3::ZERO, |deg| Quat::from_axis_angle(p.dir, deg.to_radians()) * flat(rig.forward, p.dir));
}

/// For `film::FilmPlugin`.
pub fn plugin(app: &mut App) {
    let mine = |reel: Res<Reel>| length(reel.scene()).is_some() && reel.rolling();
    app.add_systems(
        Update,
        (
            stage.before(crate::combat::apply_hits).before(crate::film::shoot),
            stunt.after(crate::player::gather_local_input).before(crate::player::player_input).before(crate::film::shoot),
        )
            .run_if(in_state(crate::AppState::InRun))
            .run_if(mine),
    );
    let asked = crate::dev_flag("--with");
    app.add_systems(Update, join_in.before(crate::film::shoot).run_if(in_state(crate::AppState::InRun)).run_if(move |reel: Res<Reel>| asked && reel.rolling()));
}
