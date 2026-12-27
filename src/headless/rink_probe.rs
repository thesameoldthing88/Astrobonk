//! `--headless 3000 --rink --planet brrrr9`, alone or with `--coop2`: the ice of Brrrr-9, held to what
//! it promises, by somebody who can skate.
//!
//! 1. He pushes off, and is faster than anybody can run; he lets go, and goes on.
//! 2. He skates once round eight of them and an elite: one ring, they look down, and a breath later
//!    eight are gone, by his hand; the elite is short of a third and stands beside the hole; whoever
//!    went through it comes up over the horizon.
//! 3. He stands in it himself: ten health, cold, and out on the ice again.
//! 4. A row of penguins takes hold of him, and he is slower for it; one sharp stop, and they are off.
//! 5. One of them is knocked into the others, and they go down too.

use crate::content::enemies::EnemyKind;
use crate::enemies::{spawn_enemy, Boss, Enemy, EnemyAssets};
use crate::planet::CurrentPlanet;
use crate::player::{InputIntent, LocalPlayer, Player};
use crate::run::{PlayerState, RunState};
use crate::sphere::{arc_dist, offset_dir};
use crate::worlds::brrrr9::cut::{Rink, COLD_DAMAGE, HUSH};
use crate::worlds::brrrr9::helper::RinkTelemetry;
use crate::worlds::brrrr9::lay;
use bevy::prelude::*;

/// How wide his ring is, and how long he may take for it (s).
const RING: f32 = 5.0;
const PATIENCE: f32 = 12.0;

#[derive(Resource, Default, Debug)]
pub struct RinkProbe {
    pub on: bool,
    step: usize,
    t: f32,
    crowd: Vec<(Entity, Vec3)>,
    elite: Option<(Entity, f32)>,
    // what was measured
    top: f32,
    coasts: f32,
    ring_secs: f32,
    area: f32,
    kills: (u64, u64),
    looked: bool,
    sank: u32,
    elite_left: Option<(f32, bool)>,
    way_out: f32,
    dunk: Option<(f32, f32, bool)>,
    pulled: (f32, f32),
    shaken: u32,
    bowled: u32,
    broke: Vec<String>,
}

impl RinkProbe {
    pub fn from_args(args: &[String]) -> Self {
        Self { on: args.iter().any(|a| a == "--rink"), ..default() }
    }

    pub fn on(probe: Res<Self>) -> bool {
        probe.on
    }

    fn next(&mut self) {
        self.step += 1;
        self.t = 0.0;
    }
}

const DONE: usize = 9;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn stage(
    mut commands: Commands,
    time: Res<Time>,
    mut probe: ResMut<RinkProbe>,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    (assets, mut rink, told): (Res<EnemyAssets>, ResMut<Rink>, Res<RinkTelemetry>),
    mut me: Query<(&mut Player, &mut PlayerState, &mut InputIntent), With<LocalPlayer>>,
    mut others: Query<(&mut Player, &mut PlayerState), Without<LocalPlayer>>,
    mut horde: Query<(Entity, &mut Enemy), Without<Boss>>,
) {
    let Ok((mut p, mut ps, mut go)) = me.single_mut() else { return };
    let r = planet.radius;
    let mid = lay::rinks()[0].mid;
    let (x, z) = (lay::rinks()[0].along, lay::rinks()[0].across);
    let mut rng = rand::thread_rng();
    probe.t += time.delta_secs();
    let t = probe.t;
    // (nobody shoots, nobody else is about, and nothing he has makes him any different)
    if probe.step < DONE {
        // (he has it in his hand, and it never goes off)
        ps.weapons = vec![crate::run::WeaponInstance { kind: crate::content::weapons::WeaponKind::Wrench, level: 1, cd: 1.0e6 }];
        ps.stats.max_hp = 100.0;
        ps.iframes = if probe.step == 4 { 0.0 } else { 0.2 };
        if probe.step != 4 {
            ps.hp = 100.0;
        }
        for (mut o, mut os) in &mut others {
            // (his friend stands on the snow a long way off, and lives)
            os.weapons.clear();
            os.hp = os.stats.max_hp;
            if arc_dist(o.dir, -mid, r) > 6.0 {
                (o.dir, o.vel_t) = (-mid, Vec3::ZERO);
            }
        }
        let mine: Vec<Entity> = probe.crowd.iter().map(|c| c.0).chain(probe.elite.map(|e| e.0)).collect();
        for (e, en) in &horde {
            if !mine.contains(&e) && !(probe.step >= 5 && en.kind == EnemyKind::Helper) {
                commands.entity(e).try_despawn();
            }
        }
    }
    (go.jump, go.slide, go.slide_held, go.jump_held, go.blink) = (false, false, false, false, false);
    let mut wish = Vec3::ZERO;
    let flat = |v: Vec3, up: Vec3| (v - up * v.dot(up)).normalize_or(x);
    let put = |p: &mut Player, d: Vec3, v: Vec3| {
        (p.dir, p.vel_t, p.vel_r, p.height, p.grounded) = (d, v, 0.0, 0.0, true);
    };
    match probe.step {
        // ---- pushing off, and letting go
        0 => {
            put(&mut p, offset_dir(mid, x, -14.0, r), Vec3::ZERO);
            rink.holes.clear();
            probe.next();
        }
        1 => {
            wish = if t < 2.0 { flat(x, p.dir) } else { Vec3::ZERO };
            if t < 2.0 {
                probe.top = p.vel_t.length();
            } else {
                probe.coasts = p.vel_t.length() / probe.top.max(0.1);
            }
            if t > 2.7 {
                let n = 8;
                for i in 0..n {
                    let a = i as f32 / n as f32 * std::f32::consts::TAU;
                    let d = offset_dir(mid, x * a.cos() + z * a.sin(), 1.9, r);
                    let e = spawn_enemy(&mut commands, &assets, &planet, EnemyKind::Shambler, d, false, 3.0, 1.0, &mut rng);
                    probe.crowd.push((e, d));
                }
                let d = offset_dir(mid, x, 0.4, r);
                let e = spawn_enemy(&mut commands, &assets, &planet, EnemyKind::Bruiser, d, true, 3.0, 1.0, &mut rng);
                probe.elite = Some((e, 0.0));
                probe.crowd.push((e, d));
                put(&mut p, offset_dir(mid, x, RING, r), z * 9.0);
                rink.tracks.clear();
                probe.kills.0 = run.kills;
                probe.next();
            }
        }
        // ---- once round
        2 => {
            let out = flat(p.dir, mid);
            let far = arc_dist(mid, p.dir, r);
            let round = flat(mid.cross(out), p.dir);
            wish = (round - flat(out, p.dir) * ((far - RING) * 0.5 + 0.55).clamp(-1.0, 1.0)).normalize_or(round) * 0.72;
            for (e, d) in &probe.crowd {
                if let Ok((_, mut en)) = horde.get_mut(*e) {
                    en.dir = *d;
                }
            }
            if let Some(h) = rink.holes.first() {
                (probe.ring_secs, probe.area) = (t, h.area());
                probe.next();
            } else if t > PATIENCE {
                probe.broke.push(format!("he went round for {PATIENCE} s and closed nothing ({far:.1} m off the middle)"));
                probe.step = 4;
                probe.next();
            }
        }
        // ---- they look down; and they go
        3 => {
            let live = probe.crowd.iter().filter(|(e, _)| horde.get(*e).is_ok_and(|(_, en)| en.hp > 0.0)).count();
            if t < HUSH - 0.2 {
                probe.looked = live == probe.crowd.len();
                if let Some((e, full)) = probe.elite.as_mut() {
                    *full = horde.get(*e).map_or(0.0, |(_, en)| en.hp);
                }
            }
            if t > HUSH + 0.6 {
                probe.sank = rink.sunk;
                probe.kills.1 = run.kills;
                let hole = rink.holes.first().cloned();
                if let (Some(h), Some((e, full))) = (&hole, probe.elite) {
                    probe.elite_left = horde.get(e).ok().map(|(_, en)| (en.hp / full.max(1.0), !h.holds(en.dir)));
                    probe.way_out = rink.way_out(h.mid).map_or(0.0, |(d, _)| arc_dist(h.mid, d, r));
                }
                if let Some(h) = hole {
                    put(&mut p, h.mid, Vec3::ZERO);
                }
                ps.iframes = 0.0;
                probe.next();
            }
        }
        // ---- his turn
        4 => {
            if t > 0.05 && probe.dunk.is_none() && ps.cold > 0.0 {
                probe.dunk = Some((0.0, 0.0, false));
            }
            if let Some(d) = probe.dunk.as_mut() {
                d.0 = d.0.max(100.0 - ps.hp);
                d.1 = d.1.max(p.height);
                d.2 = p.grounded && !rink.water(p.dir);
            }
            if t > 2.2 {
                for (e, _) in std::mem::take(&mut probe.crowd) {
                    commands.entity(e).try_despawn();
                }
                probe.elite = None;
                rink.holes.clear();
                put(&mut p, offset_dir(mid, x, -10.0, r), Vec3::ZERO);
                let e = spawn_enemy(&mut commands, &assets, &planet, EnemyKind::Helper, offset_dir(mid, x, -18.0, r), false, 3.0, 1.0, &mut rng);
                let _ = e;
                probe.next();
            }
        }
        // ---- somebody to hold on to
        5 => {
            if told.most >= 6 || t > 9.0 {
                probe.next();
            }
        }
        6 => {
            // (up and down the rink with all of them on him)
            wish = flat(x, p.dir);
            probe.pulled = (told.most as f32, p.vel_t.length());
            if t > 1.4 {
                probe.next();
            }
        }
        7 => {
            wish = if t < 0.9 && p.vel_t.length() > 0.6 { -p.vel_t.normalize_or_zero() } else { Vec3::ZERO };
            probe.shaken = told.shaken;
            if t > 1.0 {
                let spot = offset_dir(mid, z, 6.0, r);
                let way = flat(x, spot);
                for i in 0..6 {
                    let d = offset_dir(spot, way, 1.5 * i as f32, r);
                    let e = spawn_enemy(&mut commands, &assets, &planet, EnemyKind::Shambler, d, false, 30.0, 1.0, &mut rng);
                    probe.crowd.push((e, d));
                }
                probe.next();
            }
        }
        8 => {
            if (t > 0.03) && t - time.delta_secs() <= 0.03 {
                let (e, d) = probe.crowd[0];
                if let Ok((_, mut en)) = horde.get_mut(e) {
                    en.knock = flat(x, d) * 15.0;
                }
            }
            probe.bowled = told.bowled;
            if t > 2.5 {
                probe.next();
            }
        }
        _ => {}
    }
    go.wish = wish;
}

pub fn report(world: &World) -> bool {
    let p = world.resource::<RinkProbe>();
    if !p.on {
        return true;
    }
    let mut bad = p.broke.clone();
    let mut ask = |ok: bool, what: String| {
        if !ok {
            bad.push(what);
        }
    };
    ask(p.step == DONE, format!("he only got as far as step {} of {DONE}", p.step));
    ask(p.top > crate::config::PLAYER_RUN_SPEED * 1.15, format!("after two seconds of pushing he does {:.1} m/s", p.top));
    ask((0.5..0.97).contains(&p.coasts), format!("a while after letting go {:.0}% of it is left", p.coasts * 100.0));
    ask((30.0..160.0).contains(&p.area), format!("his ring has {:.0} m²", p.area));
    ask(p.looked, "they were gone before they had looked down".into());
    ask(p.sank == 8, format!("{} of 8 went through", p.sank));
    ask(p.kills.1 >= p.kills.0 + 8, format!("eight went through and {} were counted", p.kills.1 - p.kills.0));
    ask(p.elite_left.is_some_and(|(k, out)| (0.5..0.8).contains(&k) && out), format!("the elite: {:?} (left of it, beside the hole)", p.elite_left));
    ask((40.0..90.0).contains(&p.way_out), format!("they come up {:.0} m further round", p.way_out));
    ask(p.dunk.is_some_and(|d| (COLD_DAMAGE * 0.5..COLD_DAMAGE * 1.6).contains(&d.0) && d.1 > 0.8 && d.2), format!("he stood in the water: {:?} (what it cost, how high he popped, whether he is out)", p.dunk));
    ask(p.pulled.0 >= 4.0, format!("only {} penguins took hold of him", p.pulled.0));
    ask(p.pulled.1 < p.top * 0.75, format!("with {} on him he still does {:.1} m/s", p.pulled.0, p.pulled.1));
    ask(p.shaken >= 4, format!("a sharp stop shook {} of them off", p.shaken));
    ask(p.bowled >= 2, format!("one that was knocked into a row of five took {} with him", p.bowled));
    println!(
        "RINK: {:.1} m/s, {:.0}% left of it; a ring of {:.0} m² in {:.1} s, {} through, up {:.0} m further round; the elite {:?}; a dunk {:?}; {} penguins and {:.1} m/s, {} shaken off; {} bowled over",
        p.top, p.coasts * 100.0, p.area, p.ring_secs, p.sank, p.way_out, p.elite_left, p.dunk, p.pulled.0, p.pulled.1, p.shaken, p.bowled
    );
    for b in &bad {
        println!("FAIL: RINK: {b}");
    }
    if bad.is_empty() {
        println!("RINK OK");
    }
    bad.is_empty()
}
