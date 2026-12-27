//! `--journey`: the whole road, from the first crater to the garden, on foot. The clocks are wound on
//! and nobody can die of it, but everything that happens is the game's own doing: the small ones come
//! at their marks, the bell is rung on every other world (and on the rest he comes by himself), he is
//! beaten, paid for, his chest opened, and the squad goes in at the door and comes out on the next
//! world. What was promised about any of it is asked at every stop (`docs/ACT_THREE.md` §1, §10), and
//! one thing not kept is a FAIL. With `--coop2` there are two of them; with `--guests` as well it is
//! the guest's hand that is on every other bell, chest and knob, the way it comes from a joiner.
//!
//! `--journey --balance`: nothing is wound on and nothing is staged. A bot that cannot die walks the
//! whole road at its own pace, does what an ordinary player does with his gold, and at every door it
//! is written down what it holds. That is what the lunch box is measured against (`lunch::ROWS`).

use crate::bosses::{phases, Boss, Fight, Step};
use crate::config::*;
use crate::content::enemies::BossKind;
use crate::content::items::ItemKind;
use crate::content::journey::{self, HOME};
use crate::content::Rarity;
use crate::door::{self, FrontDoor, HoardChest, ANSWERED, HOLD, HUSH};
use crate::enemies::Enemy;
use crate::interact::{InteractKind, Interactable, Thing, Use};
use crate::messages::{Everybody, HitBy, HitMsg};
use crate::passage;
use crate::pickups::{Pickup, PickupKind};
use crate::planet::CurrentPlanet;
use crate::player::{LocalPlayer, Player, PlayerId};
use crate::run::{ChoicePanel, PlayerState, RunPhase, RunResult, RunState, UpgradeOption};
use crate::save::MetaSave;
use crate::sphere;
use bevy::prelude::*;
use std::collections::HashSet;

/// What he is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Does {
    /// He has only just come. (He looks about him first.)
    #[default]
    Lands,
    /// The first of the small ones, and the second.
    First,
    Second,
    /// He has his finger on the bell, or lets it be.
    Rings,
    /// It is ringing.
    Listens,
    /// He is here.
    Fights,
    /// He is down: whether it was paid for, and his chest.
    Counts,
    Opens,
    /// In at the door.
    Goes,
    /// Home: he looks in at the window, and lies down for somebody.
    Garden,
    Arrived,
}

#[derive(Resource, Default)]
pub struct Road {
    pub on: bool,
    pub measures: bool,
    squad: bool,
    guests: bool,
    /// The bot keeps still.
    pub holding: bool,
    does: Does,
    /// Seconds of it, and the row of the road.
    t: f32,
    stage: Option<usize>,
    /// What was seen on this world.
    here: Here,
    /// Level, weapon levels and gold as he left the last one, and how long the run was then.
    left: Option<(u32, u32, u64, f32)>,
    dark: f32,
    been: Vec<usize>,
    fails: Vec<String>,
    notes: Vec<String>,
}

#[derive(Default)]
struct Here {
    crowd: usize,
    /// Where everybody stood while the bell rang.
    stood: Vec<(Entity, Vec3)>,
    /// The clock as he fell, and the titles of the cards out of his chest.
    fell: Option<f32>,
    cards: HashSet<String>,
    /// How many cards were promised.
    owed: u8,
    said: Vec<String>,
    came: Option<f32>,
    shots: usize,
    act: Option<crate::garden::evening::Act>,
}

impl Road {
    pub fn from_args(args: &[String]) -> Self {
        let has = |f: &str| args.iter().any(|a| a == f);
        Self { on: has("--journey"), measures: has("--balance"), squad: has("--coop2"), guests: has("--guests"), ..default() }
    }

    /// Whose hand it is, on this world: in company the guest's, on every other one.
    fn hand(&self) -> u8 {
        u8::from(self.guests && self.stage.is_some_and(|s| s % 2 == 0))
    }

    /// Whether he rings here.
    fn rings(&self) -> bool {
        self.stage.is_some_and(|s| s % 2 == 0 || s == HOME)
    }

    fn next(&mut self, does: Does) {
        (self.does, self.t) = (does, 0.0);
    }

    fn need(&mut self, kept: bool, what: impl Into<String>) {
        if !kept {
            let world = self.stage.map_or("nowhere".into(), |s| format!("{:?}", journey::stop(s).world));
            self.fails.push(format!("{world}, {:?}: {}", self.does, what.into()));
        }
    }

    /// Nothing more is coming (`run_headless` stops there).
    pub fn over(&self) -> bool {
        self.on && (self.does == Does::Arrived || self.fails.len() > 12)
    }
}

/// Where somebody has The Static Radio in his pocket: The Static is a minute and a half early, and
/// whoever waits there comes all the same.
const RADIO: usize = 3;

/// How much of the clock is left when he has rung, by row (s): whole minutes are paid for.
const RINGS_AT: [f32; 6] = [5.0 * 60.0 + 25.0, 0.0, 2.0 * 60.0 + 25.0, 0.0, 6.0 * 60.0 + 25.0, 0.0];

pub fn plugin(app: &mut App) {
    let args: Vec<String> = std::env::args().collect();
    let road = Road::from_args(&args);
    let (on, measures) = (road.on, road.measures);
    app.insert_resource(road);
    if !on {
        return;
    }
    if measures {
        crate::lunch::weigh();
        app.add_systems(Update, strolls.after(super::bot_drive).before(crate::interact::interact_system).before(crate::player::player_physics).run_if(crate::playing));
        return;
    }
    app.add_systems(
        Update,
        walks
            .after(super::bot_drive)
            .before(crate::interact::interact_system)
            .before(crate::interact::resolve_uses)
            .before(crate::player::player_physics)
            .before(crate::combat::apply_hits)
            .before(crate::director::run_clock)
            .run_if(crate::playing),
    )
    .add_systems(PostUpdate, watches);
}

type Horde<'w, 's> = Query<'w, 's, (Entity, &'static mut Enemy, Option<(&'static Boss, &'static Fight)>), Without<crate::interact::Pot>>;

/// So long as it can be hurt it is hurt, as far as this part of its fight goes. (The last one does
/// not fall: somebody has to answer him. And a worm that hangs in the air on all its beads is not
/// beaten before they are.)
fn finish(horde: &mut Horde, parts: &Query<(), With<crate::bosses::Part>>, by: Option<Entity>, who: u8, hits: &mut MessageWriter<HitMsg>, uses: &mut MessageWriter<Use>, spare: impl Fn(BossKind) -> bool) {
    let mut last = false;
    let mut blow = |id: Entity| {
        hits.write(HitMsg { source: by, target: id, amount: 1.0e6, crit: false, knock: Vec3::ZERO, by: HitBy::Other });
    };
    for (id, mut e, b) in &mut *horde {
        let Some((b, f)) = b.filter(|(b, f)| f.step != Step::Enter && !spare(b.kind)) else { continue };
        let floor = phases(b.kind)[f.phase as usize].until * e.max_hp;
        if floor > 0.0 {
            e.hp = e.hp.min(floor);
        } else if b.kind == BossKind::HollowCosmonaut {
            // (the telephone on his screen: `bosses::cosmonaut::ANSWER`)
            uses.write(Use { by: who, thing: Thing(33), paid: 0 });
        } else {
            last = true;
            blow(id);
        }
    }
    if last {
        for (id, mut e, _) in horde.iter_mut().filter(|(id, ..)| parts.contains(*id)) {
            e.hp = e.hp.min(1.0);
            blow(id);
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn walks(
    time: Res<Time>,
    mut road: ResMut<Road>,
    mut run: ResMut<RunState>,
    (planet, save): (Res<CurrentPlanet>, Res<MetaSave>),
    mut men: Query<(Entity, &PlayerId, &mut Player, &mut PlayerState, Has<LocalPlayer>)>,
    doors: Query<(&Transform, &Interactable), (With<FrontDoor>, Without<Player>)>,
    open: Query<(&Transform, &Interactable), (Without<FrontDoor>, Without<Player>)>,
    chest: Query<&Transform, (With<HoardChest>, Without<Player>)>,
    mut horde: Horde,
    coins: Query<&Pickup>,
    parts: Query<(), With<crate::bosses::Part>>,
    mut acts: ResMut<crate::input::Acts>,
    mut hits: MessageWriter<HitMsg>,
    mut uses: MessageWriter<Use>,
) {
    let (dt, r, road) = (time.delta_secs(), planet.radius, &mut *road);
    if road.does == Does::Arrived || run.result.is_some() {
        return;
    }
    road.t += dt;
    if road.t > if road.does == Does::Garden { 80.0 } else { 60.0 } {
        let stands: Vec<_> = horde.iter().filter_map(|(_, e, b)| b.map(|(b, f)| (b.kind, f.phase, f.step, e.hp / e.max_hp))).collect();
        road.need(false, format!("nothing came of it in a minute: {stands:?}"));
        road.next(Does::Arrived);
        return;
    }
    for (.., mut ps, _) in &mut men {
        (ps.hp, ps.dead) = (ps.stats.max_hp, false);
    }
    let stop = journey::stop(run.stage);
    let (minis, last) = journey::marks(run.stage);
    let by_himself = if run.static_radio { last.max(STATIC_RADIO_LEAD_SECS) } else { last };
    let bosses: Vec<BossKind> = horde.iter().filter_map(|(.., b)| b.map(|(b, _)| b.kind)).collect();
    let me = men.iter().find(|(.., me)| *me).map(|(e, ..)| e);
    let hand = road.hand();
    let door = door::stands(planet.kind);

    // ---- another world
    if road.stage != Some(run.stage) {
        road.stage = Some(run.stage);
        road.here = Here::default();
        road.next(Does::Lands);
        road.been.push(run.stage);
        let (clock, fights) = (journey::clock(run.stage), stop.fight.is_some());
        road.need(planet.kind == stop.world && r == stop.world.def().radius, format!("this is {:?}, {r} m", planet.kind));
        road.need(run.from == 0, format!("the run began at {}", run.from));
        road.need(!fights || (run.timer - clock).abs() < 0.3 && run.elapsed < 0.3, format!("the clock says {:.1} of {clock}", run.timer));
        road.need(!run.boss_spawned && !run.teleporter_open && run.rung.is_none() && run.hoard.is_none() && !run.static_active, "something of the last world is still going on");
        road.need(doors.iter().len() == 1, format!("{} doors", doors.iter().len()));
        for (tf, _) in &doors {
            let off = sphere::arc_dist(tf.translation.normalize_or_zero(), door, r);
            road.need(off < 0.1, format!("the door stands {off:.1} m from where it should"));
        }
        road.need(men.iter().len() == 1 + usize::from(road.squad), format!("{} of them came", men.iter().len()));
        for (.., mut ps, _) in &mut men {
            ps.items.retain(|i| i.kind != ItemKind::StaticRadio);
            if run.stage == RADIO {
                ps.add_item(ItemKind::StaticRadio, Rarity::Epic);
            }
        }
        for (_, id, p, ps, local) in &men {
            let off = sphere::arc_dist(p.dir, Vec3::Y, r);
            road.need(off < 5.0 && !ps.dead, format!("player {} is {off:.1} m from where one lands", id.0));
            let Some((level, weapons, gold, secs)) = road.left.filter(|_| local) else { continue };
            let has = (ps.level, ps.weapons.iter().map(|w| w.level).sum::<u32>(), ps.gold);
            road.need(has.0 >= level && has.1 >= weapons && has.2 >= gold, format!("he had {:?} and has {has:?}", (level, weapons, gold)));
            road.need((run.total_elapsed - secs).abs() < 0.3, format!("the way here cost {:.1} s of the run", run.total_elapsed - secs));
        }
        road.need(journey::fight(planet.kind).is_some() || run.nobody_fights(), "whether anybody fights here is not one question");
    }
    // (he goes about his business till it is his turn)
    road.holding = road.does > Does::Lands;
    let mut at = |dir: Vec3, off: f32| {
        for (_, id, mut p, ..) in &mut men {
            let way = Quat::from_axis_angle(dir, id.0 as f32 * 1.1) * sphere::tangent_frame(dir).0;
            super::pin(&mut p, sphere::offset_dir(dir, way, off, r));
        }
    };

    match road.does {
        Does::Lands => {
            road.here.crowd = road.here.crowd.max(horde.iter().filter(|(_, e, b)| b.is_none() && e.speed > 0.0).count());
            let shut = doors.iter().all(|(_, i)| !i.used);
            if road.t < 5.0 {
                return;
            }
            road.need(shut, "there is a door, and no ringing at it");
            let (crowd, cap) = (road.here.crowd, planet.kind.def().crowd);
            if stop.fight.is_some() {
                road.need(crowd > 0 && crowd <= cap.saturating_add(40), format!("{crowd} of them in five seconds, and there may be {cap}"));
                road.next(Does::First);
                run.timer = minis[0] + 0.25;
            } else {
                road.need(crowd == 0 && road.here.shots == 0, format!("{crowd} of them where nobody fights, and he has fired {} times", road.here.shots));
                road.need(run.elapsed == 0.0 && run.timer == journey::clock(run.stage), format!("a clock runs where nobody fights: {:.1} s", run.elapsed));
                road.next(Does::Rings);
            }
        }
        Does::First | Does::Second => {
            let which = usize::from(road.does == Does::Second);
            let want = stop.fight.as_ref().map(|f| f.minis[which]);
            at(sphere::offset_dir(door, sphere::tangent_frame(door).1, r * 0.8, r), 1.5);
            if road.here.came.is_none() {
                if !bosses.is_empty() {
                    road.here.came = Some(road.t);
                    road.need(bosses.iter().all(|b| Some(*b) == want), format!("{bosses:?} came at the mark, and not {want:?}"));
                    road.need(run.timer <= minis[which] && run.timer > minis[which] - 0.5, format!("it came at {:.1}, and the mark is {}", run.timer, minis[which]));
                } else if road.t > 2.0 {
                    road.need(false, format!("nobody came at the {} mark", minis[which]));
                    road.next(Does::Rings);
                }
                return;
            }
            finish(&mut horde, &parts, me, 0, &mut hits, &mut uses, |_| false);
            if bosses.is_empty() {
                road.here.came = None;
                if which == 0 {
                    road.need(run.reward_chest.is_some(), "the first of the small ones left no chest");
                    run.timer = minis[1] + 0.25;
                    road.next(Does::Second);
                } else {
                    run.timer = if road.rings() { RINGS_AT[run.stage] } else { by_himself + 0.25 };
                    road.next(Does::Rings);
                }
            }
        }
        Does::Rings => {
            road.need(!run.boss_spawned || !road.rings(), "he was here before anybody rang");
            if !road.rings() {
                // he comes by himself
                at(sphere::offset_dir(door, sphere::tangent_frame(door).1, r * 0.8, r), 1.5);
                if run.boss_spawned || road.t > 2.0 {
                    road.need(run.boss_spawned && run.rung.is_none(), "nobody rang, and nobody came at the last mark");
                    road.need(run.static_active == run.static_radio, format!("The Static is {}, and there is {} radio", if run.static_active { "up" } else { "down" }, if run.static_radio { "a" } else { "no" }));
                    road.next(Does::Fights);
                }
                return;
            }
            at(door, 1.7);
            if let Some(rung) = run.rung {
                let held = road.t;
                road.need(rung.by == hand, format!("player {} is said to be at the door, and it was {hand}", rung.by));
                road.need(hand > 0 || (held - HOLD).abs() < 0.2, format!("he held it {held:.2} s and not {HOLD}"));
                road.next(Does::Listens);
            } else if hand > 0 {
                if road.t > HOLD {
                    uses.write(Use { by: hand, thing: Thing::BELL, paid: 0 });
                }
            } else {
                acts.poke(crate::input::Act::Use);
            }
        }
        Does::Listens => {
            at(door, 1.7);
            let ago = run.rung.map_or(99.0, |r| r.ago);
            // (whoever was hit just before is still on his way)
            if road.here.stood.is_empty() && ago > 0.8 {
                road.here.stood = horde.iter().filter(|(e, ..)| !parts.contains(*e)).map(|(id, e, _)| (id, e.dir)).collect();
            }
            // (and whoever is pushed or pulled goes where he is pushed)
            road.here.stood.retain(|(id, _)| horde.get(*id).is_ok_and(|(_, e, _)| e.knock.length_squared() < 0.05));
            if ago < HUSH - 0.05 && ago > HUSH - 0.2 {
                let went = road.here.stood.iter().filter_map(|(id, was)| horde.get(*id).ok().map(|(_, e, _)| (sphere::arc_dist(e.dir, *was, r), e.kind))).max_by(|a, b| a.0.total_cmp(&b.0));
                road.need(went.is_none_or(|w| w.0 < 0.25), format!("somebody went on walking while it rang: {went:?}"));
            }
            if stop.fight.is_none() {
                // at Home nobody comes, and nobody opens: he looks in at the window (`garden::probe`)
                road.need(bosses.is_empty() && !run.boss_spawned, format!("he rang at Home, and {bosses:?} came"));
                if run.rung.is_none() || road.t > 8.0 {
                    road.need(!run.teleporter_open && run.rung.is_none() && run.evening.rang == 1, format!("he rang at Home, and she heard it {} times", run.evening.rang));
                    road.next(Does::Garden);
                }
                return;
            }
            if ago < ANSWERED - 0.05 {
                road.need(!run.boss_spawned, format!("he came {ago:.2} s after the bell"));
            } else if run.boss_spawned || ago > ANSWERED + 0.3 {
                road.need(run.boss_spawned, "somebody rang, and he did not come");
                if road.squad {
                    let said = road.here.said.iter().any(|s| s.contains("AT THE DOOR"));
                    road.need(said, format!("nobody reads who is at the door: {:?}", road.here.said));
                }
                road.next(Does::Fights);
            }
        }
        Does::Fights => {
            at(sphere::offset_dir(door, sphere::tangent_frame(door).1, r * 0.8, r), 1.5);
            if road.here.came.is_none() && !bosses.is_empty() {
                road.here.came = Some(road.t);
                let want = stop.fight.as_ref().map(|f| f.boss);
                road.need(bosses.iter().all(|b| Some(*b) == want), format!("{bosses:?} answered, and not {want:?}"));
            }
            finish(&mut horde, &parts, me, hand, &mut hits, &mut uses, |_| false);
            if run.boss_dead {
                // (once The Static is up there is nothing left to be early for)
                road.here.fell = Some(if run.static_active { 0.0 } else { run.timer });
                road.next(Does::Counts);
            }
        }
        Does::Counts => {
            // (the one who only wanted to go home takes his time, and the clock waits for him: `bosses::loud`)
            let takes = if stop.fight.as_ref().is_some_and(|f| f.boss == BossKind::HollowCosmonaut) { 20.0 } else { 0.4 };
            let way = open.iter().filter(|(_, i)| i.kind == InteractKind::Teleporter).map(|(tf, _)| sphere::arc_dist(tf.translation.normalize_or_zero(), door, r)).fold(f32::MAX, f32::min);
            let runs = run.static_active || road.here.fell.is_some_and(|f| run.timer < f);
            if road.t < 0.4 || road.t < takes && !(way < f32::MAX && runs) {
                return;
            }
            let fell = road.here.fell.unwrap_or(0.0);
            let (early, world) = ((fell / 60.0) as u8, planet.kind);
            road.here.owed = 1 + early / 2;
            let cards = run.hoard.map(|h| h.cards);
            road.need(cards == Some(road.here.owed), format!("he fell with {fell:.0} s on the clock, and there are {cards:?} cards in his chest"));
            let paid = coins.iter().filter(|c| matches!(c.kind, PickupKind::Gold(n) if n == GOLD_A_MINUTE / 10)).count() + road.here.said.iter().filter(|s| s.contains("EARLY:")).count();
            road.need(early == 0 || paid > 0, format!("{early} minutes early, and nobody was paid for them"));
            road.need(early == 0 || road.here.said.iter().any(|s| s.starts_with(&format!("{early} MINUTE"))), format!("{early} minutes early, and what one reads is {:?}", road.here.said));
            road.need(run.teleporter_open, "he is down, and the door is shut");
            road.need(way < 1.0, format!("the way out is {way:.1} m from the door"));
            road.need(runs, "the clock has stopped, and it should run until The Static");
            let c = &save.counters;
            let next = journey::stop(journey::next(run.stage).unwrap_or(0));
            let open = if next.fight.is_some() { save.is_open(next.world) } else { c.way_is_open() };
            road.need(c.beaten.get(&world) == Some(&1) && open, format!("he is down, the save has {:?}, and {:?} is {}", c.beaten, next.world, if open { "open" } else { "shut" }));
            road.next(Does::Opens);
        }
        Does::Opens => {
            if let Some(tf) = chest.iter().next() {
                at(tf.translation.normalize_or(Vec3::Y), 1.3);
                if road.t > 0.3 && (road.t * 5.0).fract() < 0.2 {
                    if hand > 0 {
                        uses.write(Use { by: hand, thing: Thing::HOARD, paid: 0 });
                    } else {
                        acts.poke(crate::input::Act::Use);
                    }
                }
            }
            let (got, owed) = (road.here.cards.len(), road.here.owed as usize);
            if run.hoard.is_none() && got >= owed || road.t > 12.0 {
                road.need(run.hoard.is_none() && got == owed, format!("his chest is {}, and {got} of {owed} cards were laid out", if run.hoard.is_some() { "shut" } else { "open" }));
                road.next(Does::Goes);
            }
        }
        Does::Garden => {
            use crate::garden::{self, evening::{self, Act}};
            let e = run.evening;
            if road.here.act != Some(e.act) {
                road.here.act = Some(e.act);
                road.t = 0.0;
            }
            road.need(!run.teleporter_open && horde.is_empty(), "somebody came to Home, or the door is open");
            let mut lay = |thing: Thing| if hand > 0 { uses.write(Use { by: hand, thing, paid: 0 }); } else { acts.poke(crate::input::Act::Use) };
            match e.act {
                Act::Walk => {
                    at(garden::spot(garden::AT_THE_WINDOW.x, garden::AT_THE_WINDOW.z), 0.3);
                    if road.t > 0.3 {
                        lay(garden::PEER);
                    }
                }
                Act::Window if e.t < 0.2 => road.need(e.is_there(hand), format!("player {hand} looked in, and {:b} are at the window", e.there)),
                Act::Comes => {
                    if let Some(him) = e.him {
                        at(him.dir, 5.0);
                        if road.t > 9.0 {
                            lay(garden::LIE);
                        }
                    }
                }
                // (and nobody can leave before the last note)
                Act::Lies => road.need(run.result.is_none() && e.lies(hand), "he does not lie there any more"),
                Act::Dark => road.need(e.him.is_some_and(|h| e.bed.is_some_and(|b| (sphere::arc_dist(h.dir, b.0, r) - evening::MEET).abs() < 0.05)), "it is dark, and they have not met"),
                _ => {}
            }
        }
        Does::Goes => {
            at(door, 1.7);
            if road.t > 0.5 {
                let (level, weapons, gold) = men.iter().find(|(.., me)| *me).map(|(.., ps, _)| (ps.level, ps.weapons.iter().map(|w| w.level).sum(), ps.gold)).unwrap_or_default();
                road.left = Some((level, weapons, gold, run.total_elapsed));
                if hand > 0 {
                    uses.write(Use { by: hand, thing: Thing::WAY_OUT, paid: 0 });
                } else {
                    acts.poke(crate::input::Act::Use);
                }
            }
            if road.t > 3.0 {
                road.need(false, "the door is open, and there is no going through it");
                road.next(Does::Arrived);
            }
        }
        Does::Arrived => {}
    }
}

/// What everybody reads, how many cards there were, and how long it was dark.
fn watches(
    time: Res<Time<Real>>,
    mut road: ResMut<Road>,
    (run, save, panel, phase): (Res<RunState>, Res<MetaSave>, Res<ChoicePanel>, Res<RunPhase>),
    (mut everybody, mut fired): (MessageReader<Everybody>, MessageReader<crate::armory::WeaponFired>),
    mut before: Local<Option<(passage::Between, usize, u64, f32)>>,
) {
    let road = &mut *road;
    road.here.said.extend(everybody.read().filter_map(|e| e.line.clone()));
    road.here.shots += fired.read().count();
    if *phase != RunPhase::Playing && panel.title.starts_with("HIS CHEST") {
        road.here.cards.insert(panel.title.clone());
    }
    match (run.between, *before) {
        (Some(b), None) => {
            road.dark = 0.0;
            let next = door::leads_to(run.stage, save.counters.way_is_open());
            road.need(b.door as usize == run.stage && b.to as usize == next, format!("the door leads from {} to {}, and not to {next}", b.door, b.to));
            *before = Some((b, run.stage, run.kills, run.total_elapsed));
        }
        // (a blow that was on its way when he took hold of the knob still counts)
        (Some(_), Some((b, from, ..))) if road.dark < 0.1 => {
            road.dark += time.delta_secs();
            *before = Some((b, from, run.kills, run.total_elapsed));
        }
        (Some(_), Some((_, _, kills, secs))) => {
            road.dark += time.delta_secs();
            let went = (run.kills - kills, run.total_elapsed - secs);
            road.need(went == (0, 0.0), format!("the world goes on while they are between two of them: {went:?}"));
        }
        (None, Some((b, from, ..))) => {
            *before = None;
            let (took, all) = (road.dark, passage::LEAVES + b.shot + passage::CHART);
            road.need((took - all).abs() < 0.25, format!("it was {took:.2} s from the door to the next world, and not {all:.2}"));
            road.need(run.stage == b.to as usize, format!("they came out on {}", run.stage));
            let doors = save.counters.doors.get(&journey::stop(from).world).copied();
            road.need(doors == Some(1), format!("he has been through that door once, and the save says {doors:?}"));
        }
        _ => {}
    }
    if run.result.is_some() && road.does != Does::Arrived {
        road.need(run.result == Some(RunResult::Victory) && road.stage == Some(HOME), format!("it ended with {:?}", run.result));
        let c = &save.counters;
        road.need(c.best_road == 5 && c.golden.len() == 5 && c.way_is_open(), format!("all of it in one breath, and the save has {} worlds and {} in gold", c.best_road, c.golden.len()));
        road.next(Does::Arrived);
    }
}

/// `--journey --balance`: what the ordinary player does that the bot does not.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn strolls(
    time: Res<Time>,
    mut road: ResMut<Road>,
    (run, save): (Res<RunState>, Res<MetaSave>),
    planet: Res<CurrentPlanet>,
    mut me: Query<(Entity, &mut Player, &mut PlayerState), With<LocalPlayer>>,
    things: Query<(&Transform, &Interactable, &Thing), Without<Player>>,
    hoard: Query<&Transform, (With<HoardChest>, Without<Player>)>,
    mut horde: Horde,
    parts: Query<(), With<crate::bosses::Part>>,
    mut acts: ResMut<crate::input::Acts>,
    mut hits: MessageWriter<HitMsg>,
    mut uses: MessageWriter<Use>,
    mut paid: Local<f32>,
) {
    let Ok((id, mut p, mut ps)) = me.single_mut() else { return };
    *paid -= time.delta_secs();
    let (dt, r, here) = (time.delta_secs(), planet.radius, p.dir);
    if road.stage != Some(run.stage) {
        road.stage = Some(run.stage);
        road.next(Does::Lands);
        let (weapons, things) = (ps.weapons.iter().map(|w| w.level).sum::<u32>(), ps.items.iter().map(|i| i.count()).sum::<u32>());
        println!(
            "  HOLDS at {:?}: t={:.0}s level={} weapons={} of {} things={things} gold={} chests={} kills={} worth={:.0}",
            planet.kind, run.total_elapsed, ps.level, weapons, ps.weapons.len(), ps.gold, run.chest_opens, run.kills, crate::lunch::worth(&ps)
        );
    }
    let quick = PLAYER_RUN_SPEED * ps.move_speed_mult() * 0.85;
    // (true once he is there)
    let mut towards = |to: Vec3, reach: f32| {
        let there = sphere::arc_dist(here, to, r) < reach;
        let way = (to - here * to.dot(here)).normalize_or_zero();
        (p.vel_t, p.facing) = (if there { Vec3::ZERO } else { way * quick }, way);
        there
    };
    if run.nobody_fights() {
        road.next(Does::Arrived);
        return;
    }
    // he is given three quarters of a minute to beat him, and a hand if he cannot
    if run.boss_spawned && !run.boss_dead {
        road.t += dt;
        if road.t > 45.0 {
            finish(&mut horde, &parts, Some(id), 0, &mut hits, &mut uses, |b| !b.def().is_stage_boss);
        }
        return;
    }
    if run.teleporter_open {
        let there = match hoard.iter().next() {
            Some(tf) => towards(tf.translation.normalize_or(Vec3::Y), 1.5),
            None => towards(door::stands(planet.kind), 1.8),
        };
        if there {
            acts.poke(crate::input::Act::Use);
        }
        return;
    }
    // whenever he can pay for a chest he goes and gets what is in it (as the page does that opens
    // over its lid, and there are no pages here: `ui::panels::chest_panel`)
    let price = crate::interact::chest_price(run.chest_opens, ps.stats.chest_discount);
    if ps.gold >= price && *paid <= 0.0 {
        let near = things.iter().filter(|(_, i, _)| i.kind == InteractKind::Chest && !i.used).map(|(tf, i, t)| (tf.translation.normalize_or(Vec3::Y), i, t));
        if let Some((to, chest, thing)) = near.min_by(|a, b| b.0.dot(here).total_cmp(&a.0.dot(here))) {
            if towards(to, 1.6) {
                let (item, grade) = chest.chest_item.unwrap_or_else(|| crate::run::roll_item(&ps, ps.stats.luck, &mut rand::thread_rng()));
                let card = UpgradeOption::item(item, grade, &ps);
                ps.gold -= price;
                ps.apply_upgrade(&card, &save, run.greed_stacks);
                uses.write(Use { by: 0, thing: *thing, paid: price });
                *paid = 0.5;
            }
        }
    }
}

/// Was every promise kept, at every stop?
pub fn report(world: &World) -> bool {
    let road = world.resource::<Road>();
    if !road.on || road.measures {
        return true;
    }
    let worlds: Vec<String> = road.been.iter().map(|s| format!("{:?}", journey::stop(*s).world)).collect();
    let mut fails = road.fails.clone();
    if road.been != [0, 1, 2, 3, 4, HOME] || world.resource::<RunState>().result != Some(RunResult::Victory) {
        fails.push(format!("he got as far as {} ({:?} for {:.0} s)", worlds.join(", "), road.does, road.t));
    }
    let who = if road.guests { "a host and his guest" } else if road.squad { "two of them" } else { "one man" };
    if fails.is_empty() {
        println!("JOURNEY OK: {who}, {}, and in at the door. {}", worlds.join(", "), road.notes.join("; "));
    }
    for f in &fails {
        println!("FAIL: the journey: {f}");
    }
    fails.is_empty()
}
