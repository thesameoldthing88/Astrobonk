//! The host's half: whose turn it is, whom it is after, and on whom it comes down.

use super::*;
use crate::enemies::{spawn_enemy_at, tick_enemy, SpatialHash};
use crate::interact::{Pot, Use};
use crate::planet::PropColliders;
use crate::player::PlayerId;
use bevy::ecs::system::SystemParam;
use std::collections::HashMap;
use std::f32::consts::TAU;
use crate::met::{Who, Whose};

/// What went on, for the tests.
#[derive(Resource, Default, Debug)]
pub struct Ledger {
    /// Moves struck, blows that landed on an astronaut, on the horde, bodies thrown.
    pub strikes: HashMap<Does, u32>,
    pub landed: u32,
    pub mowed: u32,
    pub thrown: u32,
    /// Phases entered, by whom.
    pub entered: Vec<(BossKind, u8)>,
    /// Who picked up the Party Line, and who answered the Cosmonaut (their player ids).
    pub picked: Vec<u8>,
    pub answered: Option<u8>,
    /// Pulled off the ground by a heartbeat, or carried through the planet.
    pub fell: u32,
    pub rode: u32,
    /// Seconds somebody stood in the Cosmonaut's light, while that is what it takes.
    pub lit: f32,
    /// How long each of them stood, and in which of its fights for how long.
    pub stood: HashMap<BossKind, [f32; 4]>,
    // ---- Brrrr-9 ----
    /// Bodies skated into one of them, its own knocked into it, front axles in the water, seconds it
    /// went after a mark, bodies over the ramp, and goals.
    pub checked: u32,
    pub sent: u32,
    pub axles: u32,
    pub steered: f32,
    pub ramps: u32,
    pub goals: u32,
}

/// Somebody a boss can be after.
#[derive(Clone, Copy, Debug)]
pub struct Soul {
    pub id: Entity,
    pub dir: Vec3,
    pub high: f32,
    pub vel: Vec3,
    pub grounded: bool,
}

/// Everything a fight happens in.
#[derive(SystemParam)]
pub struct Arena<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub time: Res<'w, Time>,
    pub planet: Res<'w, CurrentPlanet>,
    pub run: ResMut<'w, RunState>,
    pub assets: Res<'w, EnemyAssets>,
    rocks: Option<Res<'w, PropColliders>>,
    hash: Res<'w, SpatialHash>,
    #[allow(clippy::type_complexity)]
    pub crowd: Query<'w, 's, &'static Enemy, (Without<Boss>, Without<Part>, Without<Pot>)>,
    #[allow(clippy::type_complexity)]
    watchers: Query<'w, 's, (Entity, &'static Enemy), (With<cosmonaut::Watches>, Without<Boss>, Without<Part>, Without<Pot>)>,
    #[allow(clippy::type_complexity)]
    pub parts: Query<'w, 's, (Entity, &'static mut Enemy, &'static mut Part), Without<Boss>>,
    pub shafts: Query<'w, 's, (Entity, &'static mut Part), Without<Enemy>>,
    #[allow(clippy::type_complexity)]
    people: Query<'w, 's, (Entity, &'static mut Player, &'static PlayerState, &'static PlayerId), Without<Enemy>>,
    pub grips: Query<'w, 's, &'static mut cosmonaut::Grip>,
    hurts: MessageWriter<'w, PlayerHitMsg>,
    kills: MessageWriter<'w, KillMsg>,
    pub hits: MessageWriter<'w, HitMsg>,
    shoves: MessageWriter<'w, crate::coop::CoopFxMsg>,
    pub everybody: MessageWriter<'w, Everybody>,
    pub ledger: ResMut<'w, Ledger>,
    hush: Res<'w, Hush>,
    sky: Res<'w, crate::events::Event>,
    /// The ice, and what has been cut into it (Brrrr-9).
    pub rink: Option<Res<'w, crate::worlds::brrrr9::cut::Rink>>,
    pub souls: Local<'s, Vec<Soul>>,
}

/// The one whose turn it is.
pub struct Me<'a> {
    pub id: Entity,
    pub kind: BossKind,
    pub e: &'a mut Enemy,
    pub f: &'a mut Fight,
    pub dt: f32,
}

impl Me<'_> {
    /// The tangent toward somewhere.
    pub fn toward(&self, to: Vec3) -> Vec3 {
        toward(self.e.dir, to).unwrap_or(self.f.way)
    }

    /// Come round to face `want` (a tangent), no faster than `rate` radians a second.
    pub fn turn(&mut self, want: Vec3, rate: f32) {
        self.f.way = turned(self.f.way, want, self.e.dir, rate * self.dt);
    }

    /// Go straight on.
    pub fn go(&mut self, planet: &CurrentPlanet, speed: f32) {
        (self.e.dir, self.f.way) = walked(self.e.dir, self.f.way, speed * self.dt, planet.radius);
    }

    pub fn through(&self) -> f32 {
        self.f.through(self.kind)
    }
}

/// Four times a second whoever stands in something that goes on hurting is hurt by it again.
const TICKS: f32 = 0.25;

impl Arena<'_, '_> {
    /// Whoever is nearest to `dir`.
    pub fn nearest(&self, dir: Vec3) -> Option<Soul> {
        self.souls.iter().copied().max_by(|a, b| a.dir.dot(dir).total_cmp(&b.dir.dot(dir)))
    }

    /// Metres from one place to another.
    pub fn arc(&self, a: Vec3, b: Vec3) -> f32 {
        sphere::arc_dist(a, b, self.planet.radius)
    }

    /// Where he will be in so many seconds if he goes on as he is.
    pub fn ahead(&self, s: &Soul, secs: f32) -> Vec3 {
        sphere::advance(s.dir, s.vel, self.planet.surface(s.dir), secs).0
    }

    pub fn ground(&self) -> Ground<'_> {
        Ground { planet: &self.planet, rocks: self.rocks.as_ref().map_or(&[], |r| &r.0) }
    }

    /// Bring it down on everybody who is in it: Milo, whoever is with him, and the horde (of whom
    /// it caught so many).
    pub fn land(&mut self, (by, kind): (Entity, BossKind), damage: f32, th: &Threat, clock: f32, dt: f32) -> u32 {
        let beat = (clock / TICKS).floor() != ((clock - dt) / TICKS).floor();
        let wave = matches!(th.shape, Shape::Wave { .. });
        // (a wave is on a man for a tenth of a second)
        if th.dose == Dose::While && !beat && !wave {
            return 0;
        }
        let from = self.planet.surface_point(th.shape.middle(self.planet.radius));
        let ground = self.ground();
        let caught: Vec<Soul> = self.souls.iter().copied().filter(|s| s.high <= th.high && th.shape.depth(s.dir, ground) > 0.0).collect();
        let amount = damage * th.worth;
        for s in caught {
            if amount > 0.0 {
                self.hurts.write(PlayerHitMsg { victim: s.id, amount, from, attacker: Some(by), who: Some(Who::Boss(kind)) });
                self.ledger.landed += 1;
            }
            // (somebody who is on his way up already does not go up twice)
            if let (Some((up, out)), true) = (th.throws, th.dose == Dose::Once || s.grounded) {
                self.throw(&s, up, th.shape.outward(s.dir) * out);
            }
        }
        // The horde: its small fry goes flying, and an elite feels it. (Light and dust are its own
        // weather. It has been out in them for years.)
        if matches!(th.shape, Shape::Flood { .. } | Shape::Outside { .. }) || th.dose == Dose::While && !beat {
            return 0;
        }
        let swept = match th.shape {
            Shape::Wave { at, r, deep, pace } => Shape::Disc { at, r: r + deep, hole: (r - pace * TICKS).max(0.01) },
            other => other,
        };
        let mut near: Vec<Entity> = self.hash.near(from, swept.reach() + 1.5).map(|(e, _)| e).collect();
        // (no weapon sees those who watch television, and his boots do not look)
        near.extend(self.watchers.iter().map(|(id, _)| id));
        let mut mowed = 0;
        for id in near {
            let Ok(foe) = self.crowd.get(id) else { continue };
            if foe.hp <= 0.0 || foe.hover > th.high || swept.depth(foe.dir, self.ground()) <= -0.3 {
                continue;
            }
            let share = match (foe.elite, th.dose) {
                (false, Dose::Once) => 1.05,
                (false, Dose::While) => 0.55,
                (true, Dose::Once) => 0.22,
                (true, Dose::While) => 0.08,
            };
            let amount = foe.max_hp * share;
            self.hits.write(HitMsg { source: None, target: id, amount, crit: false, knock: swept.outward(foe.dir) * 9.0, by: HitBy::Other });
            mowed += 1;
        }
        self.ledger.mowed += mowed;
        mowed
    }

    /// Throw a body: here, and (by the same message a friend's shove goes by) on the machine of
    /// whoever is in it.
    pub fn throw(&mut self, s: &Soul, up: f32, out: Vec3) {
        let Ok((_, mut p, ps, pid)) = self.people.get_mut(s.id) else { return };
        if ps.dead {
            return;
        }
        p.vel_t += out;
        p.vel_r = p.vel_r.max(up);
        p.grounded = false;
        p.rising = false;
        p.height = p.height.max(0.05);
        self.ledger.thrown += 1;
        self.shoves.write(crate::coop::CoopFxMsg { fx: crate::coop::CoopFx::Shove { target: pid.0, vel: out, pop: up }, from_wire: false });
    }

    /// A ring of the horde comes over the horizon round whoever is nearest to `dir`.
    pub fn reinforce(&mut self, dir: Vec3, many: usize) {
        let Some(victim) = self.nearest(dir) else { return };
        let sc = Scaling::for_run(&self.run, self.souls.len().max(1));
        // (they respect the live cap like every other spawn, L20)
        let many = many.min(sc.live_cap.saturating_sub(self.crowd.iter().count()));
        let mut rng = rand::thread_rng();
        let table = crate::content::enemies::spawn_table(self.planet.kind);
        let mut by_kind = vec![0u32; EnemyKind::ALL.len()];
        for e in &self.crowd {
            by_kind[e.kind.index()] += 1;
        }
        // (at least as late in the stage as a mid-fight mix)
        let late = scaling::mix_secs(self.run.timer, self.run.stage).max(300.0);
        let (t, b) = sphere::tangent_frame(victim.dir);
        for i in 0..many {
            let a = i as f32 / many as f32 * TAU + rng.gen_range(-0.2..0.2);
            let dir = sphere::offset_dir(victim.dir, t * a.cos() + b * a.sin(), crate::reach::over(rng.gen_range(SPAWN_ARC.0..SPAWN_ARC.1), self.planet.radius), self.planet.radius);
            let Some(row) = crate::content::enemies::pick_spawn(table, late, &by_kind, sc.party_spawn, &mut rng) else { continue };
            by_kind[row.kind.index()] += 1;
            spawn_enemy_at(&mut self.commands, &self.assets, &self.planet, row.kind, dir, false, &sc, &mut rng);
        }
    }

    /// Somebody has gone who was never beaten: what he leaves is as much as if he had been.
    pub fn gone_home(&mut self, id: Entity, who: BossKind, dir: Vec3) {
        self.kills.write(KillMsg {
            pos: self.planet.surface_point(dir) + dir,
            dir,
            kind: None,
            boss: Some(who),
            elite: true,
            xp: 50.0,
            is_boss: true,
            is_miniboss: false,
            is_pot: false,
            affixes: Default::default(),
            by: None,
        });
        self.commands.entity(id).try_despawn();
    }

    /// Is there no ice there any more (Brrrr-9)?
    pub fn under_water(&self, dir: Vec3) -> bool {
        self.rink.as_ref().is_some_and(|r| r.water(dir))
    }

    /// Whose doing it is, if it has to be somebody's: whoever is nearest.
    pub fn last_hand(&self, me: &Me) -> HitBy {
        self.nearest(me.e.dir).map_or(HitBy::Other, |s| HitBy::Deed(s.id))
    }

    /// One thrown along each of these ways, from its chest.
    pub fn toss(&mut self, me: &Me, ways: &[Vec3], speed: f32, worth: f32) {
        let from = self.planet.surface_point(me.e.dir) + me.e.dir;
        for heading in ways {
            self.commands.spawn((
                crate::enemies::EnemyProjectile { dir: me.e.dir, heading: *heading, speed, damage: me.e.damage * worth, life: 3.0, hover: 1.0 },
                Whose(Who::Boss(me.kind)),
                Mesh3d(self.assets.proj_mesh.clone()),
                MeshMaterial3d(self.assets.proj_mat.clone()),
                Transform::from_translation(from),
                StageScoped,
            ));
        }
    }

    /// Twelve bolts at once, all the way round, at the height of a man's chest.
    pub fn spray(&mut self, me: &Me, many: usize, speed: f32, worth: f32) {
        let (t, b) = sphere::tangent_frame(me.e.dir);
        let from = self.planet.surface_point(me.e.dir) + me.e.dir;
        for i in 0..many {
            let a = i as f32 / many as f32 * TAU;
            self.commands.spawn((
                crate::enemies::EnemyProjectile { dir: me.e.dir, heading: t * a.cos() + b * a.sin(), speed, damage: me.e.damage * worth, life: 5.0, hover: 1.0 },
                Whose(Who::Boss(me.kind)),
                Mesh3d(self.assets.proj_mesh.clone()),
                MeshMaterial3d(self.assets.proj_mat.clone()),
                Transform::from_translation(from),
                StageScoped,
            ));
        }
    }
}

/// HOST: every fight there is, one frame of it.
#[allow(clippy::type_complexity)]
pub fn run_fights(mut w: Arena, mut bosses: Query<(Entity, &mut Enemy, &mut Boss, &mut Fight, &mut Transform), Without<Part>>, mut deals: Local<Vec<Threat>>) {
    let dt = w.time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let _clock = probe::stopwatch("fight", !bosses.is_empty());
    let souls: Vec<Soul> = w
        .people
        .iter()
        .filter(|(_, _, ps, _)| !ps.dead)
        .map(|(id, p, ..)| Soul { id, dir: p.dir, high: p.height, vel: p.vel_t, grounded: p.grounded })
        .collect();
    *w.souls = souls;
    // (somebody waits for an answer: whoever else is about waits with him)
    let him = bosses.iter().find(|(_, _, b, ..)| b.is_done()).map(|(_, e, ..)| e.dir);
    for (id, mut e, mut boss, mut f, mut tf) in &mut bosses {
        if e.hp <= 0.0 {
            continue;
        }
        let kind = boss.kind;
        let table = phases(kind);
        tick_enemy(&mut e, dt);
        e.knock = Vec3::ZERO;
        // (while they all look up, a small one who is still about looks up with them: his clock
        // stands, and what he has painted on the ground waits with it)
        if w.sky.spellbound() {
            e.speed = 0.0;
            continue;
        }
        f.clock += dt;
        if w.hush.0 && kind != BossKind::HollowCosmonaut {
            stand_by(kind, &mut e, &mut f, him, &w.souls, &w.planet, dt);
            (boss.phase, e.speed) = (f.phase, 0.0);
            place(kind, &mut e, &f, &mut tf, &w.planet, dt);
            continue;
        }
        if !f.fresh {
            f.t += dt;
        }
        w.ledger.stood.entry(kind).or_default()[(f.phase as usize).min(3)] += dt;
        if let Some(light) = cosmonaut::screen(&f, e.dir).filter(|_| kind == BossKind::HollowCosmonaut) {
            if w.souls.iter().any(|s| light.depth(s.dir, w.ground()) > -0.5) {
                w.ledger.lit += dt;
            }
        }
        let mut me = Me { id, kind, e: &mut e, f: &mut f, dt };
        // its health has come down to the line: the next fight
        let line = table[me.f.phase as usize].until;
        if me.f.step != Step::Enter && line > 0.0 && me.e.hp <= me.e.max_hp * line + 0.5 {
            me.f.enter(me.f.phase + 1);
        }
        for _ in 0..8 {
            if std::mem::take(&mut me.f.fresh) {
                begin(&mut me, &mut w);
                if me.f.fresh {
                    // (it thought better of it)
                    continue;
                }
            }
            let whole = me.f.whole(kind);
            if me.f.t < whole {
                break;
            }
            // whatever this step has announced comes down as it ends
            let last = Fight { t: whole, ..*me.f };
            deals.clear();
            threats(kind, &last, me.e.dir, &w.planet, &mut deals);
            for th in deals.iter().filter(|th| th.dose == Dose::Once && th.left <= LANDS) {
                let mowed = w.land((id, kind), me.e.damage, th, 0.0, dt);
                if (kind, last.does(kind)) == (BossKind::HollowCosmonaut, Does::Fall) {
                    cosmonaut::comes_down_on_him(me.e, mowed);
                }
            }
            if me.f.step == Step::Warn {
                *w.ledger.strikes.entry(me.f.does(kind)).or_default() += 1;
            }
            let over = me.f.t - whole;
            me.f.go_on(kind);
            me.f.t = over.min(dt);
        }
        tick(&mut me, &mut w);
        deals.clear();
        threats(kind, me.f, me.e.dir, &w.planet, &mut deals);
        for th in deals.iter().filter(|th| th.dose == Dose::While && th.left <= 0.0) {
            w.land((id, kind), me.e.damage, th, me.f.clock, dt);
        }
        boss.phase = f.phase;
        // (`enemy_contact` asks for a speed)
        e.speed = if bites(kind, &f) { kind.def().speed } else { 0.0 };
        place(kind, &mut e, &f, &mut tf, &w.planet, dt);
    }
}

/// There is a truce. Whoever of the others is in the air comes down first, on nobody; and then he
/// stands there like everybody else, and looks at the one who waits. Whatever he was at he begins
/// again when it is over.
pub(super) fn stand_by(kind: BossKind, e: &mut Enemy, f: &mut Fight, him: Option<Vec3>, souls: &[Soul], planet: &CurrentPlanet, dt: f32) {
    if f.step == Step::Enter || hidden(kind, f, planet) || track(kind, f, planet).1.abs() > 0.2 {
        f.t += dt;
        if f.t >= f.whole(kind) {
            f.go_on(kind);
            f.t = 0.0;
        }
    } else {
        if f.step != Step::Rest {
            (f.step, f.n) = (Step::Rest, f.n.wrapping_add(1));
        }
        f.t = 0.0;
        if let Some((him, to)) = him.and_then(|him| Some((him, toward(e.dir, him)?))) {
            f.way = turned(flat(f.way, e.dir), to, e.dir, 1.3 * dt);
            // (and he is in nobody's way: `cosmonaut::make_way`)
            let men: Vec<Vec3> = souls.iter().map(|s| s.dir).collect();
            e.dir = cosmonaut::gives_way(e.dir, cosmonaut::Held::of(e), him, &men, planet.radius, dt).0;
        }
    }
    f.fresh = false;
}

/// A step begins.
fn begin(me: &mut Me, w: &mut Arena) {
    if me.f.step == Step::Enter {
        let ph = &phases(me.kind)[me.f.phase as usize];
        w.ledger.entered.push((me.kind, me.f.phase));
        if me.f.phase > 0 {
            if !ph.name.is_empty() {
                // (Whose it is stands on the plate right above it. What it says about it itself is
                // `noise`)
                w.everybody.write(Everybody::hears(ph.name).and_feels(SHAKE_ENEMY_SLAM_MAX));
            }
            me.e.damage *= BOSS_ANGRIER;
        }
    }
    match me.kind {
        BossKind::CraterpillarJr | BossKind::RoverGoneWrong => small::begin(me, w),
        BossKind::Craterpillar => worm::begin(me, w),
        BossKind::Anubot => judge::begin(me, w),
        BossKind::HollowCosmonaut => cosmonaut::begin(me, w),
        BossKind::WelcomeCommittee => welcome::begin(me, w),
        BossKind::Prospector9 => prospector::begin(me, w),
        BossKind::PartyLine => party_line::begin(me, w),
        BossKind::Ballerina => ballerina::begin(me, w),
        BossKind::TheGoalie => goalie::begin(me, w),
        BossKind::TheSnowman => snowman::begin(me, w),
        BossKind::TheResurfacer => resurfacer::begin(me, w),
    }
}

/// ...and goes on.
fn tick(me: &mut Me, w: &mut Arena) {
    match me.kind {
        BossKind::CraterpillarJr | BossKind::RoverGoneWrong => small::tick(me, w),
        BossKind::Craterpillar => worm::tick(me, w),
        BossKind::Anubot => judge::tick(me, w),
        BossKind::HollowCosmonaut => cosmonaut::tick(me, w),
        BossKind::WelcomeCommittee => welcome::tick(me, w),
        BossKind::Prospector9 => prospector::tick(me, w),
        BossKind::PartyLine => party_line::tick(me, w),
        BossKind::Ballerina => ballerina::tick(me, w),
        BossKind::TheGoalie => goalie::tick(me, w),
        BossKind::TheSnowman => snowman::tick(me, w),
        BossKind::TheResurfacer => resurfacer::tick(me, w),
    }
}

/// HOST: a hand on a telephone, whoever's it is. The first one counts.
pub fn hands(mut uses: MessageReader<Use>, mut q: Query<(&Boss, &mut Fight)>, people: Query<(&Player, &crate::player::PlayerId)>, mut ledger: ResMut<Ledger>) {
    for u in uses.read() {
        for (b, mut f) in &mut q {
            if u.thing == party_line::PHONE && b.kind == BossKind::PartyLine && party_line::rings_for(&f) {
                let surprise = party_line::surprise(&f);
                f.call(surprise);
                ledger.picked.push(u.by);
                info!("THE PARTY LINE was picked up by player {}", u.by);
            }
            if u.thing == cosmonaut::ANSWER && b.kind == BossKind::HollowCosmonaut && f.is(b.kind, Does::Wait, Step::Strike) {
                f.call(cosmonaut::LEAVE);
                f.extra = u.by as f32;
                // (he looks at whoever it was)
                if let Some((p, _)) = people.iter().find(|(_, id)| id.0 == u.by) {
                    f.aim = p.dir;
                }
                ledger.answered = Some(u.by);
                info!("THE HOLLOW COSMONAUT was answered by player {}", u.by);
            }
        }
    }
}

/// Straight to the fight somebody asked for: it stands in front of him as soon as he is on his
/// feet, with the clock and the rest of the horde where they would be by then.
#[allow(clippy::too_many_arguments)]
pub fn dev_boss(
    mut commands: Commands,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    mut run: ResMut<RunState>,
    people: Query<(&Player, &PlayerState)>,
    (rocks, curtain): (Option<Res<PropColliders>>, Option<Res<crate::curtain::Curtain>>),
    mut done: Local<u8>,
) {
    let Some((kind, phase)) = asked_for() else { return };
    let big = kind.def().is_stage_boss;
    match *done {
        0 => {
            // the marks are past, and nobody else comes
            let (minis, last) = crate::content::journey::marks(run.stage);
            run.timer = if big { last + 1.0 } else { minis[usize::from(probe::late())] - 2.0 };
            run.elapsed = crate::content::journey::clock(run.stage) - run.timer;
            run.total_elapsed = run.total_elapsed.max(run.elapsed);
            run.minibosses_spawned = [true; 2];
            *done = 1;
        }
        1 => {
            // (an entrance behind a curtain is none)
            let Some((p, _)) = people.iter().find(|(p, ps)| p.grounded && !ps.dead && curtain.as_ref().is_none_or(|c| c.is_gone())) else {
                // (and not the one the clock would bring: this one is asked for)
                run.timer = run.timer.max(if big { crate::content::journey::marks(run.stage).1 + 1.0 } else { 0.0 });
                return;
            };
            if big {
                (run.timer, run.boss_spawned) = (probe::timer().unwrap_or(crate::content::journey::marks(run.stage).1 - 0.1), true);
            }
            let sc = Scaling::for_run(&run, scaling::living_party(people.iter().map(|(_, ps)| ps)));
            let far = probe::afar().unwrap_or(crate::reach::over(arrives_at(kind), planet.radius) * if phase == 0 { 1.0 } else { 0.6 });
            let dir = match stroke(kind) {
                Some(_) if phase == 0 => enters_at(&planet, rocks.as_deref(), p.dir, Some(p.facing), kind),
                _ => sphere::offset_dir(p.dir, p.facing, far, planet.radius),
            };
            let id = stand(&mut commands, &assets, &planet, dir, toward(dir, p.dir).unwrap_or(p.facing), kind, &sc);
            commands.entity(id).queue(move |mut it: EntityWorldMut| {
                if phase > 0 {
                    it.get_mut::<Fight>().unwrap().enter(phase);
                    let mut e = it.get_mut::<Enemy>().unwrap();
                    e.hp = e.max_hp * phases(kind)[phase as usize - 1].until;
                }
                if !big {
                    it.insert(MinibossSlot(u8::from(probe::late())));
                }
            });
            if let Some(other) = probe::also() {
                let on = sphere::offset_dir(p.dir, Quat::from_axis_angle(p.dir, 0.7) * p.facing, far * 0.7, planet.radius);
                let id = stand(&mut commands, &assets, &planet, on, toward(on, p.dir).unwrap_or(p.facing), other, &sc);
                commands.entity(id).insert(MinibossSlot(1));
            }
            *done = 2;
        }
        _ => {}
    }
}
