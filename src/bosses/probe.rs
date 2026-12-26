//! The staged tests: `--boss NAME [--phase N] [--mark 2]`, headless or in a window (`--dev`, with
//! `--botinput` if nobody is at the keys).
//!
//! * [`arm`]: whoever is sent to meet one of them comes with what a bot has gathered by that time of
//!   a run: the level, and the first card off as many hands. (`--bare`: with what he landed with.)
//! * [`feet`]: a pair of good feet. They see what is painted, run on into the next two seconds by
//!   the clock of the very fight that paints it, and nothing else; they need a third of a second to
//!   take a thing in, and change their mind seven times a second. What they cannot get out of,
//!   nobody can. (`--daft`: they go up to it and stand there.)
//! * [`doctor`]: headless, nobody dies of it (`--mortal`: he does), and in a window only if
//!   somebody says so (`--unhurt`). It is written down how often he would have.
//! * [`report`]: how long it stood, what it did, and whether that is a fight.

use super::*;
use crate::interact::Use;
use crate::planet::PropColliders;
use crate::player::{InputIntent, LocalPlayer, PlayerId};
use crate::save::MetaSave;
use rand::SeedableRng;
use std::collections::HashMap;
use std::f32::consts::TAU;

/// What a bot has come to by each of the marks (`--balance`, and rather less: that one never has to
/// run away): the first of the small ones, the second, and the big one.
const LEVELS: [u32; 3] = [13, 32, 34];

/// ...and by any other second of a first stage.
pub fn level_by(elapsed: f32) -> u32 {
    let (whole, (minis, last)) = (crate::content::journey::clock(0), crate::content::journey::marks(0));
    let [first, second] = minis.map(|m| whole - m);
    let along = |from: (f32, u32), to: (f32, u32)| from.1 as f32 + (to.1 as f32 - from.1 as f32) * ((elapsed - from.0) / (to.0 - from.0)).clamp(0.0, 1.0);
    let (a, b, c) = ((first, LEVELS[0]), (second, LEVELS[1]), (whole - last, LEVELS[2]));
    let level = if elapsed < a.0 { along((0.0, 1), a) } else if elapsed < b.0 { along(a, b) } else { along(b, c) };
    level.round() as u32
}
/// How long he takes to notice, and to change his mind; and how far ahead he thinks.
const NOTICES: f32 = 0.33;
const DECIDES: f32 = 0.14;
const AHEAD: [f32; 9] = [0.06, 0.18, 0.32, 0.5, 0.72, 1.0, 1.35, 1.75, 2.2];
/// He runs a little slower than he might.
const PACE: f32 = 0.92;
/// From further off than that he is not in the fight at all.
const TOO_FAR: f32 = 12.0;

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

fn headless() -> bool {
    static YES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *YES.get_or_init(|| flag("--headless"))
}

/// Is a bot walking here, and is it one that should know how to fight a boss? (Not in a scene
/// somebody else has staged.)
pub fn walks() -> bool {
    static YES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *YES.get_or_init(|| if headless() { ["--boss", "--fast-boss", "--balance", "--minibossnow"].iter().any(|f| flag(f)) } else { crate::dev_mode() && flag("--botinput") })
}

/// The second of a world's two comes at the 2:00 mark, and so may either, if somebody says so
/// (`--mark 1`, `--mark 2`).
pub fn late() -> bool {
    match std::env::args().skip_while(|a| a != "--mark").nth(1) {
        Some(n) => n == "2",
        None => asked_for().is_some_and(|(kind, _)| PlanetKind::ALL.iter().any(|&w| minibosses(w)[1] == kind)),
    }
}

/// `--also NAME`: this one is about as well (whoever was too slow for the second of the small ones
/// meets the big one with her at his side).
pub fn also() -> Option<BossKind> {
    std::env::args().skip_while(|a| a != "--also").nth(1).and_then(|n| BossKind::called(&n))
}

/// `--timer SECS`: so much is left when the big one stands there, and then The Static comes up (one in
/// three of them will be answered with it at the door).
pub fn timer() -> Option<f32> {
    std::env::args().skip_while(|a| a != "--timer").nth(1).and_then(|n| n.parse().ok())
}

/// `--off METRES`: he would rather keep that far away (a film of the light wants room for it).
fn keeps_off() -> Option<f32> {
    static OFF: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| std::env::args().skip_while(|a| a != "--off").nth(1).and_then(|n| n.parse().ok()))
}

/// `--daft`: he goes up to it, and has never heard of getting out of the way. (For a look at what
/// happens to somebody then.)
fn daft() -> bool {
    static YES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *YES.get_or_init(|| flag("--daft"))
}

/// Up to that level, with the first card off every hand on the way there.
pub fn gather(ps: &mut PlayerState, level: u32, save: &MetaSave, greed: u32, rng: &mut impl Rng) {
    while ps.level < level {
        ps.level += 1;
        // (all but The Static Radio: it winds the clock out, and that is another test's fight)
        let hand = crate::run::roll_upgrades(ps, save, rng);
        if let Some(card) = hand.into_iter().find(|c| !matches!(c, crate::run::UpgradeOption::NewItem(crate::content::items::ItemKind::StaticRadio, _))) {
            ps.apply_upgrade(&card, save, greed);
        }
    }
    ps.xp_needed = crate::run::xp_needed(level);
    ps.hp = ps.stats.max_hp;
}

/// The level and the cards he would have.
pub fn arm(save: Res<MetaSave>, run: Res<RunState>, mut q: Query<(&mut PlayerState, Has<LocalPlayer>)>, mut armed: Local<u32>) {
    let Some((kind, _)) = asked_for() else { return };
    // (nobody has to walk a bot in: he knows the way)
    if walks() {
        for (mut ps, _) in q.iter_mut().filter(|(ps, _)| ps.grace > 0.0) {
            ps.grace = 0.0;
        }
    }
    // (a drop-in may come later: everybody once)
    if q.iter().filter(|(_, me)| *me || headless()).count() as u32 <= *armed || flag("--bare") {
        return;
    }
    let level = if kind.def().is_stage_boss { LEVELS[2] } else { LEVELS[usize::from(late())] };
    // (`--seed N`: the same cards every time)
    let seed = std::env::args().skip_while(|a| a != "--seed").nth(1).and_then(|n| n.parse().ok()).unwrap_or_else(|| rand::thread_rng().gen());
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    for (mut ps, me) in &mut q {
        if !(me || headless()) || ps.level > 1 {
            continue;
        }
        gather(&mut ps, level, &save, run.greed_stacks, &mut rng);
        *armed += 1;
        let has: Vec<String> = ps.weapons.iter().map(|w| format!("{} {}", w.kind.def().name, w.level)).collect();
        println!(
            "  BOSS PROBE armed to level {level}: {} | {} items, damage x{:.2} (and he takes x{:.2}), {:.0} HP",
            has.join(", "),
            ps.items.len(),
            ps.damage_mult(),
            ps.stats.damage_taken,
            ps.stats.max_hp
        );
    }
}

/// What one of them has in mind.
#[derive(Default, Clone, Copy)]
pub struct Mind {
    next: f32,
    wish: Vec3,
    jump: bool,
    /// The last time he had a telephone in his hand.
    rang: f32,
    /// How long he has been too far off to do anything to anybody.
    away: f32,
    detour: Detour,
}

/// Somebody who walks and gets nowhere has something in front of him (two rocks side by side, as a
/// rule: there is no sliding along those). He goes round it, on the one hand and then on the other,
/// and further every time.
#[derive(Default, Clone, Copy)]
struct Detour {
    /// Where he last got anywhere, and when.
    was: (Vec3, f32),
    until: f32,
    tries: u32,
}

impl Detour {
    fn way(&mut self, at: Vec3, wish: Vec3, walks: bool, now: f32, radius: f32) -> Vec3 {
        // (the first time, he was nowhere)
        if !walks || wish.length() < 0.5 || self.was.0 == Vec3::ZERO || sphere::arc_dist(self.was.0, at, radius) > 0.5 {
            self.was = (at, now);
            if now - self.until > 4.0 {
                self.tries = 0;
            }
        } else if now - self.was.1 > 0.6 {
            (self.was.1, self.until, self.tries) = (now, now + 0.7 + 0.5 * self.tries as f32, self.tries + 1);
        }
        let hand = if self.tries % 2 == 1 { 1.3 } else { -1.3 };
        if now < self.until { Quat::from_axis_angle(at, hand) * wish } else { wish }
    }
}

/// What there is to get out of the way of, at one moment.
struct Moment {
    after: f32,
    him: Vec3,
    burns: Vec<Threat>,
    slides: bool,
    screen: Option<Shape>,
}

/// Where he goes, for everybody a bot walks.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn feet(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    rocks: Option<Res<PropColliders>>,
    bosses: Query<(&Enemy, &Boss, &Fight, &Guard)>,
    parts: Query<(&Part, Option<(&Enemy, &Transform)>), Without<Boss>>,
    crowd: Query<&Enemy, (Without<Boss>, Without<Part>, Without<crate::interact::Pot>)>,
    mut people: Query<(Entity, &mut Player, &PlayerState, &PlayerId, &mut InputIntent, Has<LocalPlayer>)>,
    mut minds: Local<HashMap<Entity, Mind>>,
    mut uses: MessageWriter<Use>,
    mut acts: ResMut<crate::input::Acts>,
    mut rig: Option<ResMut<crate::player::CamRig>>,
    mut chart: ResMut<Chart>,
) {
    // (the small one comes first: it is the one that is in the way. Unless somebody is waiting)
    let Some((e, b, f, g)) = bosses.iter().min_by_key(|(_, b, ..)| (!b.is_done(), b.kind.def().is_stage_boss)) else { return };
    let (now, dt, radius) = (time.elapsed_secs(), time.delta_secs(), planet.radius);
    if dt <= 0.0 {
        return;
    }
    let ground = Ground { planet: &planet, rocks: rocks.as_ref().map_or(&[], |r| &r.0) };
    let mut moments: Option<(Vec<Moment>, Vec<Threat>)> = None;
    let squad = people.iter().count() > 1;
    for (id, mut p, ps, pid, mut intent, me) in &mut people {
        if ps.dead || !(me || headless()) {
            continue;
        }
        let mind = minds.entry(id).or_default();
        let far = sphere::arc_dist(p.dir, e.dir, radius);
        // (two windows side by side are there to be looked at: he keeps his eyes on it)
        if let (Some(rig), Some(to), true) = (rig.as_mut(), super::toward(p.dir, e.dir), me && flag("--netlog")) {
            let ahead = flat(rig.forward, p.dir).normalize_or(to);
            rig.forward = super::turned(ahead, to, p.dir, 2.6 * dt);
        }
        // a hand on a telephone (in a squad it is often enough the host who hangs back: the long way
        // for an answer to come is over the wire)
        let host = squad && pid.0 == 0;
        let (calls, reach) = match b.kind {
            BossKind::PartyLine => (party_line::rings_for(f) && !(host && f.n % 2 == 1), party_line::REACH),
            // (he stands there and looks at it for a while, as anybody would)
            BossKind::HollowCosmonaut => (f.is(b.kind, Does::Wait, Step::Strike) && f.t > if host { 9.0 } else { 3.0 }, cosmonaut::ANSWER_REACH),
            // (it takes him a moment to understand)
            BossKind::TheHand => (hand::farewell::waves(f) && hand::farewell::clock(f) > hand::farewell::WAVES + if host { 4.0 } else { 2.2 }, f32::INFINITY),
            _ => (false, 0.0),
        };
        if calls && far < reach && now > mind.rang {
            mind.rang = now + 0.7;
            let thing = match b.kind {
                BossKind::PartyLine => party_line::PHONE,
                BossKind::TheHand => hand::farewell::WAVE_BACK,
                _ => cosmonaut::ANSWER,
            };
            if me {
                acts.poke(crate::input::Act::Use);
                intent.interact = true;
            } else {
                // (as it comes from a joiner)
                uses.write(Use { by: pid.0, thing, paid: 0 });
            }
        }
        if now >= mind.next {
            mind.next = now + DECIDES;
            mind.away = if far < TOO_FAR { 0.0 } else { mind.away + DECIDES };
            let (ahead, lands) = moments.get_or_insert_with(|| foresee(b.kind, f, e, &parts, &planet));
            // (one of a squad is always talking: whoever joined misses every third beat, so that
            // what the beat does to a joiner's body is seen here as well)
            let talking = pid.0 > 0 && f.n % 3 == 1;
            (mind.wish, mind.jump) = decide(&p, ps, talking, mind.away, (e, b.kind, f, g), ahead, lands, &parts, &crowd, ground);
        }
        // (`--trace`: what he is doing about it, twice a second)
        if me && flag("--trace") && (now * 2.0).floor() != ((now - dt) * 2.0).floor() {
            let tips: Vec<String> = parts.iter().filter_map(|(q, on)| Some((q, on?.0))).map(|(q, t)| format!("{}:{:.0}", q.idx, sphere::arc_dist(p.dir, t.dir, radius))).collect();
            println!(
                "  BOSS TRACE t={now:.1} fight {} {:?} {:.1}, {:.0} m off, parts at [{}], up {:.1}, wants {:.2}, jumps {}, has {:.1} m/s, {} of the horde within 9 m, sheet hp {:.0}, its {:.0}",
                f.phase + 1, f.step, f.t, far, tips.join(" "), p.height, mind.wish.length(), mind.jump, p.vel_t.length(),
                crowd.iter().filter(|c| c.dir.dot(p.dir) > (9.0 / radius).cos()).count(), ps.hp, e.hp
            );
        }
        let up = p.dir;
        let wish = flat(mind.wish, up) * mind.wish.length().min(1.0);
        let tries = mind.detour.tries;
        let wish = mind.detour.way(up, wish, p.grounded && !mind.jump, now, radius);
        if mind.detour.tries > tries {
            chart.round += 1;
            let touches = ground.rocks.iter().filter(|r| sphere::arc_dist(r.dir, up, radius) < r.radius + PLAYER_RADIUS + 0.3).count();
            println!(
                "  BOSS PROBE t={now:.1} he gets nowhere: {far:.0} m off in fight {}, up against {touches} things ({} tries), wants {:.1}, has {:.1} m/s, x{:.2}",
                f.phase + 1,
                tries + 1,
                mind.wish.length(),
                p.vel_t.length(),
                ps.move_speed_mult()
            );
        }
        intent.wish = wish;
        intent.jump = mind.jump && p.grounded;
        intent.jump_held = true;
        if headless() {
            // (nobody reads an intent there: `headless::bot_drive` moves the body itself)
            if p.grounded {
                p.vel_t = wish * PLAYER_RUN_SPEED * ps.move_speed_mult() * PACE;
                if wish != Vec3::ZERO {
                    p.facing = wish.normalize();
                }
            } else if planet.kind.def().gait.gravity < 0.8 * crate::config::PLAYER_GRAVITY {
                // (where a jump takes two seconds nobody goes through it like a stone: as the controller has it)
                let v = PLAYER_RUN_SPEED * ps.move_speed_mult() * PACE;
                p.vel_t = planet.kind.def().gait.under(up).steer(p.vel_t, wish, false, v, dt);
            }
            if mind.jump && p.grounded {
                (p.vel_r, p.grounded, p.rising) = (PLAYER_JUMP_VEL * ps.stats.jump_height.sqrt(), false, true);
                p.height = p.height.max(0.02);
            }
        }
        mind.jump = false;
    }
}

/// The fight as it goes on by itself, as far as anybody can tell; and what is going to land.
fn foresee(kind: BossKind, f: &Fight, e: &Enemy, parts: &Query<(&Part, Option<(&Enemy, &Transform)>), Without<Boss>>, planet: &CurrentPlanet) -> (Vec<Moment>, Vec<Threat>) {
    let seen = |th: &Threat| th.left <= 0.0 || th.whole - th.left > NOTICES;
    let mut lands = Vec::new();
    threats(kind, f, e.dir, planet, &mut lands);
    lands.extend(parts.iter().filter_map(|(p, _)| p.threat()));
    lands.retain(|th| th.dose == Dose::Once && seen(th));
    let ahead = AHEAD
        .iter()
        .map(|&after| {
            let mut m = Moment { after, him: e.dir, burns: Vec::new(), slides: false, screen: None };
            if let Some(g) = f.later(kind, after) {
                let (on, _) = track(kind, &g, planet);
                m.him = on.unwrap_or(match g.does(kind) {
                    Does::Rush if g.step == Step::Strike => walked(e.dir, f.way, 18.0 * after, planet.radius).0,
                    Does::Charge if g.step == Step::Strike => walked(e.dir, f.way, 15.0 * after, planet.radius).0,
                    Does::Walk => walked(e.dir, f.way, cosmonaut::STRIDE / cosmonaut::STEP * after, planet.radius).0,
                    _ => e.dir,
                });
                threats(kind, &g, m.him, planet, &mut m.burns);
                m.burns.retain(|th| th.dose == Dose::While && th.left <= 0.0);
                m.slides = cosmonaut::slides(&g) > 0.0 && kind == BossKind::HollowCosmonaut;
                m.screen = cosmonaut::screen(&g, m.him).filter(|_| kind == BossKind::HollowCosmonaut);
            }
            m.burns.extend(parts.iter().filter(|(p, _)| p.role == Role::Shaft).filter_map(|(p, _)| Part { t: p.t + after, ..*p }.threat()).filter(|th| th.left <= 0.0));
            m
        })
        .collect();
    (ahead, lands)
}

/// How far the best of what he carries reaches: nobody with a wrench in his hand stands five metres
/// off and hopes.
fn reaches(ps: &PlayerState) -> f32 {
    use crate::content::weapons::{Behavior::*, WeaponDef};
    // (what goes round him has no cooldown: it bites whoever it touches so often)
    let worth = |(d, level): &(WeaponDef, u32)| d.damage * d.projectiles as f32 / if d.cooldown > 0.0 { d.cooldown } else { 0.6 } * (1.0 + 0.2 * *level as f32);
    let best = ps.weapons.iter().map(|w| (w.kind.def(), w.level)).max_by(|a, b| worth(a).total_cmp(&worth(b)));
    best.map_or(f32::MAX, |(d, _)| match d.behavior {
        MeleeArc { range: r, .. } | Cone { range: r, .. } | Aura { radius: r, .. } | Hug { radius: r, .. } | Orbit { radius: r, .. } | Tether { radius: r, .. } | Repulsor { radius: r } | Toll { radius: r, .. } => r * ps.stats.size.max(1.0),
        _ => f32::MAX,
    })
}

/// Every way he could go, on foot or with a jump, and the one that costs least.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn decide(
    p: &Player,
    ps: &PlayerState,
    talking: bool,
    away: f32,
    (e, kind, f, g): (&Enemy, BossKind, &Fight, &Guard),
    ahead: &[Moment],
    lands: &[Threat],
    parts: &Query<(&Part, Option<(&Enemy, &Transform)>), Without<Boss>>,
    crowd: &Query<&Enemy, (Without<Boss>, Without<Part>, Without<crate::interact::Pot>)>,
    ground: Ground,
) -> (Vec3, bool) {
    let (ahead, lands): (&[Moment], &[Threat]) = if daft() { (&[], &[]) } else { (ahead, lands) };
    let planet = ground.planet;
    let radius = planet.radius;
    let speed = PLAYER_RUN_SPEED * ps.move_speed_mult() * PACE;
    // (he knows how long he is up there on this world)
    let pull = planet.kind.def().gait.gravity;
    let (x, z) = sphere::tangent_frame(p.dir);
    // (when everything has stopped, nobody is in anybody's way any more)
    let hush = done(kind, f.phase);
    let near: Vec<(Vec3, f32)> = crowd.iter().filter(|c| !hush && !daft() && c.hp > 0.0 && c.hover < 2.0 && c.dir.dot(p.dir) > (9.0 / radius).cos()).map(|c| (c.dir, c.scale * 0.55 + 0.9)).collect();
    // the string is a wall: it can be jumped where it is low
    let wall: Vec<(Vec3, f32, f32)> = parts
        .iter()
        .filter(|(p, _)| p.role == Role::Body && p.high > -1.0)
        .filter_map(|(p, e)| e.map(|(e, _)| (e.dir, e.scale * 0.55 + PLAYER_RADIUS + 0.35, p.high + e.scale * 0.6)))
        .collect();
    let bites = bites(kind, f);
    // whom he is after, and how near he likes to be
    let (goal, want) = match kind {
        // (and then he stands where he stood, and looks after him)
        BossKind::HollowCosmonaut if f.phase == 3 => (f.mark, 3.0),
        BossKind::TheHand if f.phase == 3 => (p.dir, 0.0),
        // whichever fingertip he can get at
        BossKind::TheHand => {
            let tips = parts.iter().filter(|(q, _)| hand::bare(f, q.idx as usize) && q.high < 6.0).filter_map(|(_, e)| e);
            let one = tips.max_by(|a, b| a.0.dir.dot(p.dir).total_cmp(&b.0.dir.dot(p.dir)));
            one.map_or((e.dir, 6.0), |(t, _)| (t.dir, t.scale * 0.55 + (reaches(ps) - 1.0).clamp(1.4, 2.6)))
        }
        // in front of him, in his light, and a little to one side: his boots come down on his way
        BossKind::HollowCosmonaut if f.phase == 0 => {
            let across = f.way.cross(e.dir);
            let side = if across.dot(p.dir) < 0.0 { -1.0 } else { 1.0 };
            // (with short arms it has to be much nearer, and on the side where the other boot is)
            let (on, beside, side) = if reaches(ps) < 6.0 { (3.9, 2.4, -cosmonaut::foot(f)) } else { (7.6, 4.3, side) };
            (sphere::offset_dir(e.dir, (f.way * on + across * beside * side).normalize(), Vec2::new(on, beside).length(), radius), 0.0)
        }
        BossKind::HollowCosmonaut => (e.dir, (e.scale * 0.55 + reaches(ps) - 1.0).clamp(3.6, 5.6)),
        BossKind::PartyLine if party_line::rings_for(f) || f.is(kind, Does::Ring, Step::Strike) || f.does(kind) == Does::Surprised => (e.dir, 2.9),
        BossKind::Prospector9 if f.is(kind, Does::Through, Step::Rest) && p.dir.dot(f.mark) > 0.0 => (f.mark, 0.0),
        BossKind::Craterpillar if f.does(kind) == Does::Choir => {
            // whoever of them is nearest
            let them = parts.iter().filter(|(q, _)| q.role == Role::Choir).filter_map(|(_, e)| e).filter(|(e, _)| e.hp > 0.0);
            (them.max_by(|a, b| a.0.dir.dot(p.dir).total_cmp(&b.0.dir.dot(p.dir))).map_or(e.dir, |(e, _)| e.dir), 4.0)
        }
        _ => (e.dir, e.scale * 0.55 + (reaches(ps) - 1.0).clamp(1.6, 3.2)),
    };
    let want = keeps_off().unwrap_or(want);
    // which way, and how far that way he goes before he stands still
    let mut ways: Vec<(Vec3, f32)> = (0..20).map(|i| i as f32 / 20.0 * TAU).map(|a| (x * a.cos() + z * a.sin(), f32::MAX)).collect();
    ways.push((Vec3::ZERO, 0.0));
    let to = |spot: Vec3| toward(p.dir, spot).map(|way| (way, sphere::arc_dist(p.dir, spot, radius)));
    // (to him, or to where he likes to be, by the shortest way)
    if let Some((way, far)) = to(goal) {
        ways.push((way, far));
        ways.push(if far > want { (way, far - want) } else { (-way, want - far) });
    }
    // a place somebody has left open for him
    for th in ahead.iter().flat_map(|m| m.burns.iter()).chain(lands) {
        let spot = match th.shape {
            // (the nearest of it)
            Shape::Flood { at, way, long, .. } => sphere::offset_dir(at, way, threat::along(at, way, p.dir, radius).0.clamp(3.0, long - 2.5), radius),
            Shape::Disc { at, hole, .. } if hole > 0.0 => at,
            Shape::Outside { at, .. } => at,
            _ => continue,
        };
        ways.extend(to(spot));
    }
    // (his shadow is on the other side of him: round him, and not through him)
    let shade = lands.iter().chain(ahead.iter().flat_map(|m| m.burns.iter())).find(|th| matches!(th.shape, Shape::Flood { .. }));
    if let Some(Shape::Flood { at, way, long, .. }) = shade.filter(|th| th.shape.depth(p.dir, ground) > -0.4).map(|th| th.shape) {
        let spot = sphere::offset_dir(at, way, threat::along(at, way, p.dir, radius).0.clamp(3.0, long - 2.5), radius);
        let room = e.scale * 0.55 + PLAYER_RADIUS + 0.7;
        let (past, beside) = toward(p.dir, spot).map_or((0.0, 0.0), |to| threat::along(p.dir, to, e.dir, radius));
        if past > 0.0 && past < sphere::arc_dist(p.dir, spot, radius) && beside.abs() < room {
            let side = if way.cross(at).dot(p.dir) < 0.0 { -1.0 } else { 1.0 };
            let corner = sphere::offset_dir(at, way.cross(at) * side, room + 0.9, radius);
            return (toward(p.dir, corner).unwrap_or(way), false);
        }
    }
    let up0 = if p.grounded { 0.0 } else { p.vel_r };
    let mut best = (f32::MAX, Vec3::ZERO, false);
    for &(way, far) in &ways {
        for jump in [false, true] {
            if jump && !p.grounded {
                continue;
            }
            let v0 = if jump { PLAYER_JUMP_VEL * ps.stats.jump_height.sqrt() } else { up0 };
            let high = |t: f32| (p.height + v0 * t - 0.5 * pull * t * t).max(0.0);
            // (no faster than gets him there by the time he thinks again, or by the time he lands)
            let pace = (far / if jump { 2.0 * v0 / pull } else { DECIDES }).min(speed);
            let at = |t: f32| if way == Vec3::ZERO { p.dir } else { sphere::offset_dir(p.dir, way, (pace * t).min(far), radius) };
            // (Neither a jump nor a walk is something he does for the fun of it. For as long as where he
            // is will do he stays there, and looks at it)
            let mut cost = if jump { 0.5 } else { 0.0 } + if way == Vec3::ZERO { 0.0 } else { 0.06 + 0.014 * far.min(speed) };
            for th in lands {
                if th.left < 2.4 && high(th.left) <= th.high {
                    let deep = th.shape.depth(at(th.left), ground);
                    if deep > -0.45 {
                        cost += 26.0 * th.worth * (1.0 + 0.35 * deep.clamp(-0.45, 6.0));
                    }
                }
            }
            for m in ahead {
                let (here, up) = (at(m.after), high(m.after));
                // (what is further off may still change)
                let k = 1.0 / (1.0 + 0.7 * m.after);
                for th in &m.burns {
                    let slack = if matches!(th.shape, Shape::Wave { .. }) { 0.7 } else { 0.35 };
                    if up <= th.high + 0.15 && th.shape.depth(here, ground) > -slack {
                        cost += 9.0 * k * th.worth;
                    }
                }
                if m.slides && up < 0.2 && !talking {
                    cost += 12.0 * k;
                }
                if let Some(light) = m.screen {
                    cost += if light.depth(here, ground) > 0.4 { 0.0 } else { 1.6 * k };
                }
                if bites {
                    let deep = e.scale * 0.55 + PLAYER_RADIUS + 0.7 - sphere::arc_dist(here, m.him, radius);
                    if deep > 0.0 && up < e.scale {
                        cost += 7.0 * k * (1.0 + deep);
                    }
                }
                if m.after < 1.1 {
                    for (dir, r) in &near {
                        cost += 1.3 * k * (1.0 - sphere::arc_dist(here, *dir, radius) / (r + 0.7)).max(0.0);
                    }
                    for (dir, r, mid) in &wall {
                        let (flat, tall) = (sphere::arc_dist(here, *dir, radius), up + 0.9 - mid);
                        cost += 6.0 * k * (1.0 - (flat * flat + tall * tall).sqrt() / (r + 0.3)).max(0.0);
                    }
                }
            }
            // (and from the other side of the world he still finds his way back; and there comes a
            // time when he has gone round the crowd for long enough, and goes through it)
            let near_him = (sphere::arc_dist(at(1.0), goal, radius) - want).abs();
            cost += (0.16 * near_him.min(30.0) + 0.06 * (near_him - 30.0).max(0.0)) * (1.0 + (away / 5.0).min(2.0));
            // (nothing gets through to it just now: there is no hurry)
            if g.take <= 0.0 && f.phase < 3 {
                cost -= 0.08 * near_him.min(12.0);
            }
            if cost < best.0 {
                best = (cost, way * (pace / speed).min(1.0), jump);
            }
        }
    }
    (best.1, best.2)
}

/// What it cost him. (Refilled every frame, before anybody could die of it.)
#[derive(Resource, Default, Debug)]
pub struct Chart {
    /// Health lost to everything since the boss came, in lives.
    pub lives: f32,
    pub worst: f32,
    /// How often somebody had to go round something.
    round: u32,
    /// Seconds since it went.
    gone: f32,
}

pub fn doctor(bosses: Query<&Fight>, mut chart: ResMut<Chart>, mut q: Query<(&mut PlayerState, Has<LocalPlayer>)>) {
    if flag("--mortal") {
        return;
    }
    for (mut ps, me) in &mut q {
        let max = ps.stats.max_hp.max(1.0);
        let lost = (max - ps.hp).max(0.0) / max;
        if lost > 0.0 {
            if me && !bosses.is_empty() {
                chart.lives += lost;
                chart.worst = chart.worst.max(lost);
            }
            ps.hp = max;
        }
        ps.dead = false;
    }
}

/// What it was that did for him: how much of it, by what, in each of his fights, and how much of it
/// came to nothing; and how far off its owner stood.
#[derive(Resource, Default)]
pub struct Tally {
    by: [HashMap<&'static str, (u32, f32)>; 4],
    lost: [f32; 4],
    off: [(f32, f32); 4],
    /// Where it stands.
    him: Vec3,
}

#[allow(clippy::type_complexity)]
pub fn tally(
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    mut hits: MessageReader<HitMsg>,
    bosses: Query<(&Boss, &Enemy, &Fight, &Guard, Has<Buried>)>,
    parts: Query<&Part>,
    men: Query<&Player>,
    mut tally: ResMut<Tally>,
) {
    let Some((kind, _)) = asked_for() else { return };
    for (_, e, f, ..) in bosses.iter().filter(|(b, ..)| b.kind == kind) {
        tally.him = e.dir;
        for p in &men {
            let off = &mut tally.off[f.phase as usize];
            *off = (off.0 + sphere::arc_dist(p.dir, e.dir, planet.radius) * time.delta_secs(), off.1 + time.delta_secs());
        }
    }
    let mut strung = Strung::default();
    for h in hits.read() {
        let part = parts.get(h.target).ok();
        let him = part.map_or(h.target, |p| p.boss);
        let Ok((b, e, f, g, _)) = bosses.get(him) else { continue };
        if b.kind != kind {
            continue;
        }
        let from = h.source.and_then(|s| men.get(s).ok()).map(|p| p.dir);
        // (what is shared out among the choir has its own health)
        let does = match part.is_some_and(|p| p.role == Role::Choir) {
            true => h.amount,
            false => g.through(strung.once(&HitMsg { target: him, ..*h }, h.target, h.amount), from, e.hp, &planet),
        };
        let n = f.phase as usize;
        let row = tally.by[n].entry(h.weapon().map_or("the rest", |w| w.def().name)).or_default();
        *row = (row.0 + 1, row.1 + does);
        if does <= 0.0 {
            tally.lost[n] += h.amount;
        }
    }
}

/// When everything stops, does it? Where each of them stood when it had (a breath after it began),
/// and whoever did not stay there. (He may have got out of somebody's way: `cosmonaut::make_way`.)
#[derive(Resource, Default)]
pub struct Stood {
    secs: f32,
    at: HashMap<Entity, Vec3>,
    pub broke: Vec<String>,
}

pub fn stood(
    time: Res<Time>,
    hush: Res<Hush>,
    planet: Res<CurrentPlanet>,
    q: Query<(Entity, &Enemy), (Without<Part>, Without<crate::interact::Pot>)>,
    him: Query<&Boss>,
    men: Query<&Player>,
    (mut hurts, mut blows): (MessageReader<PlayerHitMsg>, MessageReader<HitMsg>),
    mut s: ResMut<Stood>,
) {
    if !hush.0 {
        hurts.clear();
        blows.clear();
        (s.secs, s.at) = (0.0, HashMap::new());
        return;
    }
    s.secs += time.delta_secs();
    // (what was let go of a moment ago may still arrive)
    let settled = s.secs > 1.0;
    let mut broke: Vec<String> = hurts.read().filter(|_| settled).map(|_| "somebody was hurt".into()).collect();
    let last = s.secs < 0.2;
    broke.extend(blows.read().filter(|_| !last).map(|h| format!("a blow was struck ({:?})", h.by)));
    let men: Vec<Vec3> = men.iter().map(|p| p.dir).collect();
    let his = q.iter().find(|(id, _)| him.get(*id).is_ok_and(|b| b.is_done())).map(|(_, e)| e.dir);
    for (id, e) in q.iter().filter(|(id, _)| him.get(*id).is_ok_and(|b| !b.is_done()) || !him.contains(*id)) {
        let who = him.get(id).map_or(e.kind.def().name, |b| b.kind.def().name);
        match s.at.get(&id) {
            Some(was) if settled && his.is_none_or(|h| cosmonaut::in_the_way(*was, cosmonaut::Held(e.scale * 0.5 + 0.2, e.hover > 2.0), h, &men, planet.radius) == Vec3::ZERO) => {
                let went = sphere::arc_dist(*was, e.dir, planet.radius);
                if went > 0.5 {
                    broke.push(format!("{who} went {went:.1} m"));
                    s.at.insert(id, e.dir);
                }
            }
            None if settled => {
                broke.push(format!("{who} turned up"));
                s.at.insert(id, e.dir);
            }
            _ => _ = s.at.insert(id, e.dir),
        }
    }
    for b in broke {
        if !s.broke.contains(&b) && s.broke.len() < 8 {
            s.broke.push(b);
        }
    }
}

impl Tally {
    fn say(&self) {
        for (n, by) in self.by.iter().enumerate().filter(|(n, by)| !by.is_empty() || self.off[*n].1 > 0.0) {
            let (off, secs) = self.off[n];
            let mut by: Vec<_> = by.iter().collect();
            by.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
            let by: Vec<String> = by.iter().map(|(w, (n, d))| format!("{w} {d:.0} ({n})")).collect();
            println!("  BOSS TALLY fight {}: {:.0} s, {:.1} m off on average; {}; {:.0} came to nothing", n + 1, secs, off / secs.max(0.01), by.join(", "), self.lost[n]);
        }
    }
}

/// He has come, and he has been gone for a while: there is nothing more to see.
pub fn over(world: &mut World) -> bool {
    let Some((kind, _)) = asked_for() else { return false };
    if !world.resource::<Ledger>().stood.contains_key(&kind) || world.query::<&Boss>().iter(world).any(|b| b.kind == kind) {
        return false;
    }
    let dt = world.resource::<Time>().delta_secs();
    let mut chart = world.resource_mut::<Chart>();
    chart.gone += dt;
    chart.gone > 8.0
}

/// Where he is left standing, if it is not over in the end.
fn whereabouts(world: &mut World) -> String {
    let (him, r) = (world.resource::<Tally>().him, world.resource::<CurrentPlanet>().radius);
    let mut q = world.query_filtered::<(&Player, &PlayerState, &crate::techs::MoveTech, &InputIntent), With<LocalPlayer>>();
    let Some((p, ps, tech, intent)) = q.iter(world).next() else { return String::new() };
    let things = world.get_resource::<PropColliders>().map_or(0, |c| c.0.iter().filter(|c| sphere::arc_dist(c.dir, p.dir, r) < c.radius + PLAYER_RADIUS + 0.3).count());
    format!(
        "{:.0} m off, wants to go {:.1} and goes {:.1} m/s (x{:.2}), {:.2} m up{}, {:?}, {things} things at him",
        sphere::arc_dist(p.dir, him, r),
        intent.wish.length(),
        p.vel_t.length(),
        ps.move_speed_mult(),
        p.height,
        if p.grounded { "" } else { " in the air" },
        tech.grind
    )
}

/// What came of it, and whether that is a fight. `None`: nobody asked.
pub fn report(world: &mut World) -> Option<Result<String, String>> {
    let (kind, from) = asked_for()?;
    world.resource::<Tally>().say();
    let left = world.query::<(&Boss, &Enemy, &Fight)>().iter(world).find(|(b, ..)| b.kind == kind).map(|(b, e, f)| (e.hp / e.max_hp, f.phase, f.does(b.kind)));
    let coop = world.query::<&PlayerId>().iter(world).count() > 1;
    let me = left.map(|_| whereabouts(world)).unwrap_or_default();
    let ledger = world.resource::<Ledger>();
    let chart = world.resource::<Chart>();
    let name = kind.def().name;
    let stood = ledger.stood.get(&kind).copied().unwrap_or_default();
    let table = phases(kind);
    let secs: f32 = stood.iter().take(if matches!(kind, BossKind::HollowCosmonaut | BossKind::TheHand) { 3 } else { 4 }).sum();
    let mut struck: Vec<String> = ledger.strikes.iter().map(|(d, n)| format!("{d:?} {n}")).collect();
    struck.sort();
    let line = format!(
        "{name}: {secs:.0} s in all ({}), {}; {} blows landed on somebody and {} on the horde, {} thrown, {} fell, {} rode, picked up by {:?}, answered by {:?}; it cost him {:.1} lives (the worst blow {:.0}% of one)",
        stood.iter().take(table.len()).map(|s| format!("{s:.0}")).collect::<Vec<_>>().join(" + "),
        struck.join(", "),
        ledger.landed,
        ledger.mowed,
        ledger.thrown,
        ledger.fell,
        ledger.rode,
        ledger.picked,
        ledger.answered,
        chart.lives,
        chart.worst * 100.0,
    );
    let line = if ledger.lit > 0.0 { format!("{line}; {:.0} s in his light", ledger.lit) } else { line };
    let line = if chart.round > 0 { format!("{line}; went round something {} times", chart.round) } else { line };
    if let Some((hp, phase, does)) = left {
        return Some(Err(format!("{line}. It is still standing: {:.0}% of it, at {does:?} in fight {}, and he is {me}", hp * 100.0, phase + 1)));
    }
    let met: Vec<u8> = ledger.entered.iter().filter(|(k, _)| *k == kind).map(|(_, p)| *p).collect();
    if met != (from..table.len() as u8).collect::<Vec<_>>() {
        return Some(Err(format!("{line}. It went through fights {met:?} of {}", table.len())));
    }
    if kind == BossKind::PartyLine && ledger.picked.is_empty() && secs > 25.0 {
        return Some(Err(format!("{line}. Nobody picked up")));
    }
    if kind == BossKind::HollowCosmonaut && ledger.answered.is_none() {
        return Some(Err(format!("{line}. Nobody answered him")));
    }
    if kind == BossKind::TheHand && ledger.answered.is_none() {
        return Some(Err(format!("{line}. Nobody waved back")));
    }
    if let Some(s) = world.get_resource::<Stood>().filter(|s| !s.broke.is_empty()) {
        return Some(Err(format!("{line}. Everything had stopped, but {}", s.broke.join(", "))));
    }
    if coop && kind == BossKind::HollowCosmonaut && from <= 2 && ledger.fell == 0 {
        return Some(Err(format!("{line}. Nobody fell")));
    }
    Some(Ok(line))
}

/// `--netlog`: every step of the fight as THIS machine saw it begin, and what became of the body of
/// whoever sits at it, a line each. Two such logs side by side say whether two windows had the same
/// fight (`tools/dev/coop.sh`).
#[allow(clippy::type_complexity)]
pub fn witness(
    time: Res<Time>,
    role: Res<crate::net::NetRole>,
    planet: Res<CurrentPlanet>,
    mut began: MessageReader<Began>,
    mut uses: MessageReader<Use>,
    mut fx: MessageReader<crate::coop::CoopFxMsg>,
    bosses: Query<(&Boss, &Enemy, &Fight)>,
    me: Query<(&Player, &PlayerId), With<LocalPlayer>>,
    mut was: Local<(bool, u8)>,
    mut thrown: Local<Option<(u8, f32, f32)>>,
) {
    let Ok((p, pid)) = me.single() else { return };
    let who = format!("BOSS LOG {:?} {:7.2}", *role, time.elapsed_secs());
    for u in uses.read().filter(|u| [party_line::PHONE, cosmonaut::ANSWER, hand::farewell::WAVE_BACK].contains(&u.thing)) {
        let what = if u.thing == cosmonaut::ANSWER { "has a hand on his screen" } else if u.thing == party_line::PHONE { "has a hand on the telephone" } else { "waves back" };
        println!("{who} number {} {what}", u.by);
    }
    for g in began.read() {
        let f = &g.fight;
        println!("{who} {} {}/{:?}/{:?} #{} {:.0} m off", g.kind.def().name, f.phase + 1, f.does(g.kind), f.step, f.n, sphere::arc_dist(p.dir, g.dir, planet.radius));
    }
    // (on a joiner's machine: what the host says was done to him, and what his own body then does)
    if let Some((frames, fast, high)) = thrown.as_mut() {
        (*frames, *fast, *high) = (*frames - 1, fast.max(p.vel_r), high.max(p.height));
        if *frames == 0 {
            println!("{who} up I went: {fast:.1} m/s, {high:.1} m over the ground");
            *thrown = None;
        }
    }
    for m in fx.read() {
        if let crate::coop::CoopFx::Shove { target, vel, pop } = m.fx {
            if target == pid.0 {
                let told = if m.from_wire { "the host says it threw me" } else { "it threw me" };
                println!("{who} {told}: {pop:.1} m/s up and {:.1} off", vel.length());
                *thrown = Some((8, p.vel_r, p.height));
            }
        }
    }
    for (b, e, f) in bosses.iter().filter(|(b, ..)| b.kind == BossKind::HollowCosmonaut) {
        let slides = cosmonaut::slides(f) > 0.0;
        if slides && (!was.0 || was.1 != f.n) {
            let far = sphere::arc_dist(p.dir, e.dir, planet.radius);
            println!("{who} the ground lets go, {:.2} s into {:?}: {far:.0} m off, {}", f.t, f.does(b.kind), if p.grounded { "and I go with it" } else { "and I am in the air" });
        }
        *was = (slides, f.n);
    }
}

/// `--balance`: when each of them came, in a stage that nobody has staged, how far he had got by then,
/// and how long it stood, fight by fight.
fn minutes(run: Res<RunState>, ledger: Res<Ledger>, bosses: Query<(&Boss, &Enemy, &Fight)>, me: Query<&PlayerState, With<LocalPlayer>>, mut here: Local<Vec<(BossKind, u8)>>) {
    let now = format!("  BOSS t={:>4.0}s lvl={}", run.total_elapsed, me.iter().next().map_or(0, |ps| ps.level));
    for (b, e, f) in &bosses {
        match here.iter_mut().find(|(kind, _)| *kind == b.kind) {
            None => {
                println!("{now} {} has come, {:.0} HP", b.kind.def().name, e.max_hp);
                here.push((b.kind, f.phase));
            }
            Some((_, phase)) if *phase != f.phase => {
                *phase = f.phase;
                println!("{now} {} begins fight {}", b.kind.def().name, f.phase + 1);
            }
            _ => {}
        }
    }
    here.retain(|(kind, _)| {
        let there = bosses.iter().any(|(b, ..)| b.kind == *kind);
        if !there {
            let stood: Vec<String> = ledger.stood.get(kind).iter().flat_map(|s| s.iter()).filter(|s| **s > 0.0).map(|s| format!("{s:.0}")).collect();
            println!("{now} {} is gone, after {} s", kind.def().name, stood.join(" + "));
        }
        there
    });
}

/// `--cost`: what a boss costs this machine, piece by piece, while there is one: a line to every five
/// hundred frames. (The clock runs from here until what this gives back goes out of scope.)
pub fn stopwatch(what: &'static str, runs: bool) -> Option<Stopwatch> {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    (runs && *ASKED.get_or_init(|| flag("--cost"))).then(|| Stopwatch(what, std::time::Instant::now()))
}

pub struct Stopwatch(&'static str, std::time::Instant);

impl Drop for Stopwatch {
    fn drop(&mut self) {
        static COST: std::sync::Mutex<Vec<(&'static str, u32, f32, f32)>> = std::sync::Mutex::new(Vec::new());
        let ms = self.1.elapsed().as_secs_f32() * 1000.0;
        let Ok(mut all) = COST.lock() else { return };
        let at = all.iter().position(|c| c.0 == self.0).unwrap_or_else(|| {
            all.push((self.0, 0, 0.0, 0.0));
            all.len() - 1
        });
        let c = &mut all[at];
        (c.1, c.2, c.3) = (c.1 + 1, c.2 + ms, c.3.max(ms));
        if c.1 == 500 {
            println!("BOSS COST {:9} {:.3} ms a frame, {:.3} at most", c.0, c.2 / 500.0, c.3);
            (c.1, c.2, c.3) = (0, 0.0, 0.0);
        }
    }
}

/// `--fine N`: no step of the world is longer than an Nth of a second, however long a picture takes. On
/// a machine without a graphics card the game goes slowly then, where it would otherwise go in
/// strides of a quarter of a second, and in those nobody is ever thrown anywhere.
fn finely(mut time: ResMut<Time<Virtual>>) {
    let n = std::env::args().skip_while(|a| a != "--fine").nth(1).and_then(|n| n.parse().ok()).unwrap_or(30.0);
    time.set_max_delta(std::time::Duration::from_secs_f32(1.0 / n));
}

/// The test harness, for both games (`bosses::rules`).
pub(super) fn plug(app: &mut App) {
    let live = || in_state(crate::AppState::InRun).and(crate::world_live).and(resource_exists::<CurrentPlanet>);
    app.init_resource::<Chart>()
        .init_resource::<Tally>()
        .init_resource::<Stood>()
        .add_systems(PostUpdate, stood.run_if(crate::net::is_simulating).run_if(live()).run_if(|| asked_for().is_some()))
        .add_systems(Startup, finely.run_if(|| crate::dev_mode() && flag("--fine")))
        .add_systems(Update, minutes.after(arena::run_fights).run_if(live()).run_if(|| headless() && flag("--balance")))
        .add_systems(Update, tally.after(crate::combat::weapon_fire).before(crate::combat::apply_hits).run_if(live()).run_if(|| asked_for().is_some()))
        .add_systems(Update, arm.run_if(live()).run_if(|| asked_for().is_some()))
        .add_systems(Update, arena::dev_boss.after(arm).run_if(crate::net::is_simulating).run_if(live()).run_if(|| asked_for().is_some()))
        .add_systems(
            Update,
            // (after the other bots, who know nothing of bosses: this one has the last word, and
            // it is his that a host is told of)
            feet.after(crate::player::gather_local_input)
                .after(crate::net::bot_input)
                .after(crate::coop::autopilot_local)
                .before(crate::net::send_local_input)
                .before(crate::player::player_input)
                .before(crate::player::player_physics)
                .before(cosmonaut::fall)
                .before(party_line::phones)
                .run_if(live())
                .run_if(walks),
        )
        .add_systems(Update, witness.after(super::tell).after(crate::player::player_physics).after(crate::coop::coop_fx_presentation).run_if(live()).run_if(|| flag("--netlog") && asked_for().is_some()))
        .add_systems(
            Update,
            doctor
                .after(crate::combat::apply_player_hits)
                .before(crate::director::downed_watch)
                .run_if(live())
                .run_if(|| (headless() || flag("--unhurt")) && asked_for().is_some()),
        );
}
