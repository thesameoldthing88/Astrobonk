//! World interactables: pots, chests, the Shady Guy, shrines, the cage,
//! the microwave, moai heads, and the stage teleporter.
//!
//! What they are and what they do. What they look like hangs on them where there is a screen
//! (`scenery::dress`), so the roots spawned here are bare: a place, and what the rules know.
//!
//! Every machine runs `interact_system`, for the astronaut who sits at it. What a thing does to
//! HIM (the Shady Guy's coat, the Moai, the microwave, the cage) it settles there and then, out
//! of his own purse. What the squad has between them (the chests, the greed and magnet shrines,
//! the miniboss's cache, the way out) he can only lay a hand on: that is a `Use`, `guests` takes
//! it to the host, and the host alone settles it (`resolve_uses`). What comes of it goes to each
//! of the squad as a `Deal`, the host's own player among them, and each machine makes its own
//! man's cards of it, from his own sheet (`take_deals`, `open_hands`, `take_shares`). And what is
//! used up is in the `Ledger`, which rides with the run: a machine that missed all of it still
//! ends up standing in the same world.

use crate::bestiary::{MimicDisguise, MimicSprung, RefundMsg};
use crate::config::*;
use crate::content::items::ItemKind;
use crate::content::Rarity;
use crate::door;
use crate::fx::{self, Pcolor, ParticleAssets};
use crate::input::{Act, Acts};
use crate::messages::*;
use crate::net::NetRole;
use crate::pickups::{HorizonBound, Pickup};
use crate::planet::{random_dir, CurrentPlanet, PropColliders, StageScoped};
use crate::player::{InputIntent, LocalPlayer, Player, PlayerId};
use crate::run::{roll_item, ChoicePanel, PlayerState, RunPhase, RunState, UpgradeOption};
use crate::save::MetaSave;
use crate::sphere;
use crate::techs::GrindLines;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Component)]
pub struct Pot {
    pub broken: bool,
    /// One in ten. So far it only looks it.
    pub silver: bool,
    /// Its place in the `Ledger`.
    pub nth: u8,
}

/// What nobody aims at, for all those who would have to ask: pots, but not the one at the camp who is
/// there to be hit (`camp::Dummy`).
pub type Pottery = (With<Pot>, Without<crate::camp::Dummy>);

/// The number of a thing, dealt out as the layout puts them down. The layout is the same on
/// every machine (CLAUDE.md rule 5), so this is how one machine tells another WHICH chest.
#[derive(Component, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thing(pub u8);

impl Thing {
    /// Those that are no part of the layout: the miniboss's cache, and the way out; the bell beside
    /// it, and the chest of whoever waited there (`door`).
    pub const CACHE: Self = Self(30);
    pub const WAY_OUT: Self = Self(31);
    pub const BELL: Self = Self(29);
    pub const HOARD: Self = Self(28);
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum InteractKind {
    Chest,
    ShadyGuy,
    GreedShrine,
    MagnetShrine,
    Moai,
    Microwave,
    Cage,
    Teleporter,
    /// The guaranteed cache miniboss #1 drops (§3 run arc): free, pick one of three.
    RewardChest,
    /// The bell at the door: a finger has to be kept on it (`door::HOLD`).
    Bell,
    /// The chest of whoever waited on this world: free, and as many picks of three as there are
    /// cards in it (`door::Hoard`).
    Hoard,
    /// One of the things at the camp (`camp`).
    Camp(crate::camp::Place),
}

#[derive(Component)]
pub struct Interactable {
    pub kind: InteractKind,
    pub used: bool,
    /// Chests remember their rolled item (and its grade); shady guys their stock.
    pub chest_item: Option<(ItemKind, Rarity)>,
    pub stock: Vec<(ItemKind, Rarity, u64, bool)>, // item, grade, price, sold
}

/// Charge rings on a world.
pub const RINGS: usize = 5;

#[derive(Component)]
pub struct ChargeShrine {
    pub progress: f32,
    pub done: bool,
    /// Its place in the `Ledger`.
    pub nth: u8,
}

/// LOCAL: somebody has put his hand on a thing the squad has between them. Written on the machine
/// of whoever did; a joiner's is carried to the host (`guests`).
#[derive(Message, Clone, Copy, Debug)]
pub struct Use {
    pub by: u8,
    pub thing: Thing,
    /// What he paid for it, out of his own purse.
    pub paid: u64,
}

/// What a `Use` comes to, for one of the squad. (The order is the wire's, `guests::DealMsg`:
/// append only.)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owed {
    /// He stood in the ring when it was full: a pick of three.
    Blessing,
    /// The miniboss's cache is open: a pick of three for everybody.
    Cache,
    /// Somebody has opened a chest, and there is something in it for each of the others too (§11).
    Share,
    /// Only the news: somebody was greedy, and everybody is in for it...
    Greed,
    /// ...or has called home all the loot there is.
    Magnet,
    /// The chest of whoever waited here is open: that many picks of three for everybody.
    Hoard(u8),
    /// Somebody has given the mast at the camp a knock (`camp`).
    Knock,
}

/// LOCAL: the host's word to `to` about what `from` has done.
#[derive(Message, Clone, Copy, Debug)]
pub struct Deal {
    pub to: u8,
    pub what: Owed,
    pub from: u8,
}

/// LOCAL: there was a card in somebody else's chest for the man at this machine, and he has it
/// already. (`ui::panels` lets him see it.)
#[derive(Message, Clone, Debug)]
pub struct Gift {
    pub item: ItemKind,
    pub grade: Rarity,
    /// His sheet as it was before: whether he had one, and what it makes of him.
    pub before: Box<PlayerState>,
}

/// What the man at this machine has coming to him, until there is a moment for it.
#[derive(Resource, Default)]
pub struct Hands {
    /// A pick of three each.
    picks: VecDeque<Owed>,
    /// His part of a chest, by who opened it.
    shares: Vec<u8>,
    /// Cards that lay before him when the line went dead (`net::Kept`).
    laid: Option<(String, Vec<UpgradeOption>)>,
}

impl Hands {
    /// All of it, and whatever lies before him already. (A level-up is on his sheet.)
    pub fn gather(&mut self, table: &mut ChoicePanel) -> Self {
        let mut all = std::mem::take(self);
        if !table.is_levelup && !table.options.is_empty() {
            all.laid = Some((table.title.clone(), std::mem::take(&mut table.options)));
        }
        all
    }

    pub fn is_empty(&self) -> bool {
        self.picks.is_empty() && self.shares.is_empty() && self.laid.is_none()
    }
}

/// He has laid a hand on it, and the host has not answered yet. It is not offered to him again
/// until he was surely not heard.
#[derive(Component)]
pub struct Asked(f32);

/// Real seconds.
const ASK_AGAIN: f32 = 1.5;

/// What is left of a world.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Left {
    /// Things of the squad's that nobody has used: bit `Thing`.
    pub fresh: u32,
    /// Pots that are whole: bit `Pot::nth`.
    pub pots: u128,
    /// How full the charge rings are; at 255, one has given what it had.
    pub rings: [u8; RINGS],
}

/// What is left of THIS world: on the host as it stands there (`take_stock`), on a joiner's
/// machine as the host last told it (`guests::settle_up`).
#[derive(Resource, Clone, Copy, PartialEq, Debug, Default)]
pub struct Ledger {
    /// The world it is about: (run seed, stage).
    pub of: Option<(u64, usize)>,
    pub left: Left,
}

/// What the man at this machine has used up of a world that is nobody's but his: the Moai has
/// spoken to him, the microwave is spent, that is gone from under the coat. A joiner who drops out
/// and comes back finds it as he left it (`net::Kept`).
#[derive(Clone, Default)]
pub struct Spent {
    things: Vec<(Thing, bool, Vec<(ItemKind, Rarity, u64, bool)>)>,
    pub microwave: bool,
    free_microwave: u32,
}

impl Spent {
    pub fn of<'a>(run: &RunState, ps: &PlayerState, things: impl Iterator<Item = (&'a Thing, &'a Interactable)>) -> Self {
        Self {
            things: things.filter(|(_, it)| matches!(it.kind, InteractKind::Moai | InteractKind::ShadyGuy)).map(|(t, it)| (*t, it.used, it.stock.clone())).collect(),
            microwave: run.microwave_used,
            free_microwave: ps.free_microwave,
        }
    }

    /// ...once the same world has been laid out for him again (`spawn_interactables`).
    pub fn put_back(self, me: Entity, world: &mut World) {
        let mut q = world.query::<(&Thing, &mut Interactable)>();
        for (thing, mut it) in q.iter_mut(world) {
            if let Some((_, used, stock)) = self.things.iter().find(|(t, ..)| t == thing) {
                (it.used, it.stock) = (*used, stock.clone());
            }
        }
        if let Some(mut ps) = world.get_mut::<PlayerState>(me) {
            ps.free_microwave = self.free_microwave;
        }
    }
}

/// What the paper at the foot of the glass says: `[use] Open chest (36 gold)`. What stands in
/// the brackets is what is DONE, never a key (`ui::caps`, `ui::hud::read_prompt`).
#[derive(Resource, Default)]
pub struct InteractPrompt(pub Option<String>);

/// Chest reveal modal.
#[derive(Resource, Default)]
pub struct ChestPanel {
    pub open: bool,
    pub item: Option<(ItemKind, Rarity)>,
    pub cost: u64,
    pub chest: Option<Entity>,
    pub thing: Option<Thing>,
}

impl ChestPanel {
    /// He takes what is in it, and pays. It is his there and then; that the chest is empty now is
    /// the host's to say, as with everything the squad has between them.
    pub fn take(&self, by: PlayerId, ps: &mut PlayerState, save: &MetaSave, greed_stacks: u32, uses: &mut MessageWriter<Use>) -> bool {
        let Some((item, grade)) = self.item.filter(|_| ps.gold >= self.cost && !ps.dead) else { return false };
        ps.gold -= self.cost;
        ps.add_item(item, grade);
        ps.recompute_stats(save, greed_stacks);
        if let Some(thing) = self.thing {
            uses.write(Use { by: by.0, thing, paid: self.cost });
        }
        true
    }
}

/// Shady Guy shop modal.
#[derive(Resource, Default)]
pub struct ShopPanel {
    pub open: bool,
    pub vendor: Option<Entity>,
    pub offers: Vec<(ItemKind, Rarity, u64, bool)>,
}

/// Everything that can lie open in front of him.
#[derive(SystemParam)]
pub struct Table<'w> {
    pub phase: ResMut<'w, RunPhase>,
    pub hand: ResMut<'w, ChoicePanel>,
    pub chest: ResMut<'w, ChestPanel>,
    pub shop: ResMut<'w, ShopPanel>,
}

impl Table<'_> {
    /// Away from the chest or the coat he was bent over. A hand of cards stays where it is: that
    /// is his, and goes where he goes.
    pub fn step_back(&mut self) {
        if std::mem::take(&mut self.chest.open) | std::mem::take(&mut self.shop.open) {
            *self.phase = RunPhase::Playing;
        }
    }

    /// Everything off it.
    pub fn clear(&mut self) {
        self.step_back();
        self.hand.options.clear();
    }

    pub fn lay(&mut self, title: &str, options: Vec<UpgradeOption>) {
        *self.hand = ChoicePanel { title: title.into(), options, banishing: false, is_levelup: false };
        *self.phase = RunPhase::Modal;
    }
}

/// The miniboss cache's hand: `REWARD_CACHE_CHOICES` DISTINCT items rolled at bonus luck.
/// A fork offering the same item twice is not a fork.
pub fn reward_cache_options(ps: &PlayerState, rng: &mut impl Rng) -> Vec<UpgradeOption> {
    item_hand(ps, ps.stats.luck + REWARD_CACHE_LUCK, REWARD_CACHE_CHOICES, rng)
}

/// A shrine/Moai hand: `n` rolled items, one card per item (two grades of one item is not a
/// choice).
fn item_hand(ps: &PlayerState, luck: f32, n: usize, rng: &mut impl Rng) -> Vec<UpgradeOption> {
    let mut picked: Vec<(ItemKind, Rarity)> = Vec::new();
    for _ in 0..n * 8 {
        if picked.len() >= n {
            break;
        }
        let (item, grade) = roll_item(ps, luck, rng);
        if !picked.iter().any(|(i, _)| *i == item) {
            picked.push((item, grade));
        }
    }
    picked.into_iter().map(|(i, g)| UpgradeOption::item(i, g, ps)).collect()
}

/// Marks the one miniboss cache entity so `sync_reward_cache` can find it; remembers the
/// stage it dropped on.
#[derive(Component)]
pub struct RewardCache {
    pub stage: usize,
}

/// Keep the miniboss cache entity in step with `RunState::reward_chest`, on host AND client:
/// the host sets/clears the field (miniboss #1 dies / cache opened) and a client adopts it
/// from `RunSnapMsg`, so this one reconcile both spawns the chest where the corpse fell and
/// pops it when anyone opens it — no separate wire event to lose.
#[allow(clippy::too_many_arguments)]
pub fn sync_reward_cache(
    mut commands: Commands,
    run: Res<RunState>,
    planet: Res<CurrentPlanet>,
    props: Option<Res<PropColliders>>,
    q: Query<(Entity, &Transform, &RewardCache)>,
    particles: Option<Res<ParticleAssets>>,
    mut banners: MessageWriter<BannerMsg>,
) {
    let existing = q.iter().next();
    match (run.reward_chest, existing) {
        (Some(dir), None) => {
            // (every machine has the same rocks, so they all step out of them the same way)
            let dir = props.map_or(dir, |p| out_of_the_rocks(&planet, &p, dir, INTERACT_PROP_CLEARANCE));
            commands.spawn((
                RewardCache { stage: run.stage },
                Thing::CACHE,
                Interactable { kind: InteractKind::RewardChest, used: false, chest_item: None, stock: Vec::new() },
                stood(&planet, dir, 0.25),
            ));
            info!("REWARD miniboss cache up at {:.2?}", dir);
            banners.write(BannerMsg("MINIBOSS CACHE DROPPED: FREE PICK".into()));
        }
        (None, Some((e, tf, cache))) => {
            // A client learns of a stage change in the same snapshot that clears the field;
            // then the stage sweep takes the chest, and a gold burst would celebrate nothing.
            let opened = cache.stage == run.stage;
            if let (true, Some(pa)) = (opened, &particles) {
                fx::burst(&mut commands, pa, tf.translation, tf.translation.normalize_or_zero(), Pcolor::Gold, 28, 9.0);
            }
            // try_: the stage sweep (StageScoped) can take it in the same frame
            commands.entity(e).try_despawn();
            if opened {
                info!("REWARD miniboss cache opened");
            }
        }
        _ => {}
    }
}

/// `dir`, or the nearest place to it with `by` metres between it and anything solid: nobody
/// chooses where a miniboss falls down, and a prize inside a rock is nobody's.
pub fn out_of_the_rocks(planet: &CurrentPlanet, props: &PropColliders, mut dir: Vec3, by: f32) -> Vec3 {
    // (out of one can be into the next)
    for _ in 0..8 {
        let deep = |c: &crate::planet::PropCollider| c.radius + by - sphere::arc_dist(c.dir, dir, planet.radius);
        let Some(c) = props.0.iter().max_by(|a, b| deep(a).total_cmp(&deep(b))).filter(|c| deep(c) > 0.0) else { break };
        let out = (dir - c.dir * dir.dot(c.dir)).normalize_or(sphere::tangent_frame(c.dir).0);
        dir = sphere::offset_dir(c.dir, out, c.radius + by + 0.05, planet.radius);
    }
    dir
}

/// The root of a thing to walk up to: where it is, and nothing to look at yet. It floats `over`
/// the ground because that is where distances to it are measured from.
pub(crate) fn stood(planet: &CurrentPlanet, dir: Vec3, over: f32) -> impl Bundle {
    (
        Transform::from_translation(planet.surface_point(dir) + dir * over).with_rotation(sphere::frame_quat(dir, sphere::tangent_frame(dir).0)),
        Visibility::default(),
        StageScoped,
    )
}

/// Shady Guy price by the grade the item was ROLLED at — a Legendary-grade Borgar costs
/// what a Legendary does.
fn price(grade: Rarity, discount: f32) -> u64 {
    let base = match grade {
        Rarity::Common => 30.0,
        Rarity::Rare => 60.0,
        Rarity::Epic => 120.0,
        Rarity::Legendary => 240.0,
        Rarity::Cursed => CURSED_ITEM_PRICE,
    };
    (base * (1.0 - discount)).round().max(1.0) as u64
}

/// Where interactables may not stand: the Grind-Lines — a chest or a shrine on a rail would
/// be ridden straight through — the solid props (L7: one inside a big boulder could be
/// neither reached nor jumped onto), and somebody's doorstep. All of it is the terrain's and the
/// stage seed's, the same on every machine, so the retries it costs keep the layout stream
/// machine-independent.
pub struct Keepout<'a> {
    pub rails: &'a GrindLines,
    pub props: &'a PropColliders,
}

impl Keepout<'_> {
    fn clear(&self, d: Vec3, planet: &CurrentPlanet, by: f32) -> bool {
        self.rails.closest(d).is_none_or(|(arc, ..)| arc > GRIND_INTERACT_CLEARANCE)
            && sphere::arc_dist(d, door::stands(planet.kind), planet.radius) > door::YARD
            && self.props.0.iter().all(|c| {
                // compare cosines: no acos per prop per try
                let reach = (c.radius + by) / planet.radius;
                reach >= std::f32::consts::PI || d.dot(c.dir) < reach.cos()
            })
    }
}

/// A random direction at least `min_arc` meters (great-circle) from `avoid` and clear of
/// the `Keepout`.
fn place_dir(rng: &mut impl Rng, planet: &CurrentPlanet, keep: &Keepout, avoid: Vec3, min_arc: f32) -> Vec3 {
    place_clear(rng, planet, keep, avoid, min_arc, INTERACT_PROP_CLEARANCE)
}

/// `place_dir`, this far from anything solid.
fn place_clear(rng: &mut impl Rng, planet: &CurrentPlanet, keep: &Keepout, avoid: Vec3, min_arc: f32, by: f32) -> Vec3 {
    for _ in 0..40 {
        let d = random_dir(rng);
        if sphere::arc_dist(d, avoid, planet.radius) > min_arc && keep.clear(d, planet, by) {
            return d;
        }
    }
    random_dir(rng)
}

/// Separates the vendor-stock stream from the layout stream of the same stage seed (M1).
const SHOP_STOCK_SEED_SALT: u64 = 0x5709_C4A5_E5EE_D001;

/// Scatter all interactables for the current stage.
#[allow(clippy::too_many_arguments)]
pub fn spawn_interactables(
    commands: &mut Commands,
    planet: &CurrentPlanet,
    run: &RunState,
    ps: &PlayerState,
    save: &MetaSave,
    rails: &GrindLines,
    props: &PropColliders,
    player_dir: Vec3,
) {
    door::raise(commands, planet);
    // (and where nobody fights there is nothing else to be had, but at the camp)
    if run.nobody_fights() {
        if run.stage == crate::content::journey::CAMP {
            crate::camp::lay_out(commands, planet);
        }
        return;
    }
    let def = planet.kind.def();
    let keep = Keepout { rails, props };
    // deterministic interactable layout from the run seed — every draw of it the same on
    // every machine (CLAUDE.md rule 5)
    let layout_seed = run.run_seed.wrapping_add(run.stage as u64).wrapping_mul(0x9e37);
    let mut rng = StdRng::seed_from_u64(layout_seed);
    // Vendor stock gets its OWN stream (M1). It is rolled from a sheet (luck, items owned at
    // max, bans) that differs per machine and per carried build, and `roll_item` consumes a
    // sheet-dependent number of draws — on the layout stream that shifted every shrine, the
    // Moai, the microwave, the cage slot and all five charge rings between host and joiner.
    let mut stock_rng = StdRng::seed_from_u64(layout_seed ^ SHOP_STOCK_SEED_SALT);

    // Pots
    for nth in 0..def.pots as u8 {
        let dir = place_dir(&mut rng, planet, &keep, player_dir, 8.0);
        let silver = rng.gen_bool(0.1);
        commands.spawn((
            Pot { broken: false, silver, nth },
            crate::enemies::Enemy {
                // Pots piggyback on the enemy hash for weapon collisions? No —
                // they are their own query; this marker keeps them hittable
                // by projectiles via the hash.
                kind: crate::content::enemies::EnemyKind::Shambler,
                dir,
                hover: 0.0,
                speed: 0.0,
                damage: 0.0,
                xp: 0.0,
                hp: 1.0,
                max_hp: 1.0,
                elite: false,
                contact_cd: f32::INFINITY,
                slow: 0.0,
                knock: Vec3::ZERO,
                flash: 0.0,
                scale: 1.0,
                wobble: 0.0,
                stride: 0.0,
            },
            stood(planet, dir, 0.3),
        ));
    }

    // (numbered as they are put down)
    let mut nth = 0;
    let mut spawn_simple = |commands: &mut Commands, kind: InteractKind, dir: Vec3, stock: Vec<(ItemKind, Rarity, u64, bool)>| -> Entity {
        nth += 1;
        commands.spawn((Thing(nth - 1), Interactable { kind, used: false, chest_item: None, stock }, stood(planet, dir, 0.25))).id()
    };

    // Chests — some of them Mimics (§9). The roll is drawn for every chest from the layout
    // stream, so both machines agree which ones bite; its first breath is hashed off where
    // it stands, so the tell starts out of step from chest to chest.
    for _ in 0..7 {
        let dir = place_dir(&mut rng, planet, &keep, player_dir, 12.0);
        let mimic = rng.gen_bool(MIMIC_CHEST_CHANCE);
        let chest = spawn_simple(commands, InteractKind::Chest, dir, Vec::new());
        if mimic {
            let first = MIMIC_TELL_SECS.0 + (dir.x * 43.7 + dir.y * 9.1).fract().abs() * (MIMIC_TELL_SECS.1 - MIMIC_TELL_SECS.0);
            commands.entity(chest).insert(crate::bestiary::MimicDisguise { tell: first, breath: 0.0 });
        }
    }
    // Whatever has a front stands where it can be seen from the front.
    let front_dir = |rng: &mut StdRng, min_arc: f32| place_clear(rng, planet, &keep, player_dir, min_arc, FRONT_PROP_CLEARANCE);
    // Shady guys with pre-rolled stock (fixed at stage entry, luck applies now)
    for _ in 0..2 {
        let mut stock = Vec::new();
        for _ in 0..3 {
            let (item, grade) = roll_item(ps, ps.stats.luck, &mut stock_rng);
            stock.push((item, grade, price(grade, ps.stats.chest_discount), false));
        }
        let dir = front_dir(&mut rng, 15.0);
        spawn_simple(commands, InteractKind::ShadyGuy, dir, stock);
    }
    // Shrines
    for _ in 0..2 {
        let dir = front_dir(&mut rng, 15.0);
        spawn_simple(commands, InteractKind::GreedShrine, dir, Vec::new());
    }
    for _ in 0..2 {
        let dir = front_dir(&mut rng, 15.0);
        spawn_simple(commands, InteractKind::MagnetShrine, dir, Vec::new());
    }
    let dir = front_dir(&mut rng, 20.0);
    spawn_simple(commands, InteractKind::Moai, dir, Vec::new());
    let dir = front_dir(&mut rng, 20.0);
    spawn_simple(commands, InteractKind::Microwave, dir, Vec::new());
    // The draw happens UNCONDITIONALLY even though the cage itself is conditional.
    // `place_dir` consumes a variable number of rng draws (it retries up to 40 times), so
    // skipping it shifts every later draw — which moved all five charge shrines. Two players
    // whose saves disagree about `chimp_freed` would then stand in DIFFERENT rings, and
    // "converge on the shrine together" silently cannot work. The cage stays per-machine
    // (it is a per-machine unlock); only the rng stream is made machine-independent. (It is also
    // the last thing to get a number, so nothing's number hangs on it.)
    let cage_dir = front_dir(&mut rng, 25.0);
    if planet.kind == crate::content::planets::PlanetKind::Moon && !save.counters.chimp_freed {
        spawn_simple(commands, InteractKind::Cage, cage_dir, Vec::new());
    }

    // Charge shrines (stand in the ring)
    for nth in 0..RINGS as u8 {
        let dir = place_clear(&mut rng, planet, &keep, player_dir, 18.0, RING_PROP_CLEARANCE);
        commands.spawn((ChargeShrine { progress: 0.0, done: false, nth }, stood(planet, dir, 0.2)));
    }
}

/// The way out, as long as there is one: what can be done to the door once it is open.
#[derive(Component)]
pub struct Teleporter;

/// Keep the way out in step with `RunState::teleporter_open`, on host AND client — the
/// `sync_reward_cache` pattern. It is at the door, and every machine knows where that is
/// (`door::stands`): nobody has to be told, and nobody can be told wrong (M3).
pub fn sync_teleporter(mut commands: Commands, run: Res<RunState>, planet: Res<CurrentPlanet>, q: Query<Entity, With<Teleporter>>, mut banners: MessageWriter<BannerMsg>) {
    match (run.teleporter_open, q.iter().next()) {
        (true, None) => {
            commands.spawn((
                Teleporter,
                Thing::WAY_OUT,
                Interactable { kind: InteractKind::Teleporter, used: false, chest_item: None, stock: Vec::new() },
                stood(&planet, door::stands(planet.kind), 1.2),
            ));
            // (the camp's has never been anything else)
            if !run.nobody_fights() {
                banners.write(BannerMsg(crate::director::TELEPORTER_BANNER.into()));
            }
        }
        // a client learns of a stage change in the snapshot that shuts it; the stage sweep may
        // take it this same frame
        (false, Some(e)) => {
            commands.entity(e).try_despawn();
        }
        _ => {}
    }
}

/// HOST: a charge ring fills while astronauts stand in it, and blesses whoever is in it when it
/// is full.
pub fn charge_shrines(
    time: Res<Time>,
    mut run: ResMut<RunState>,
    squad: Query<(&Transform, &PlayerState, &PlayerId, Has<LocalPlayer>), With<Player>>,
    mut q: Query<(&mut ChargeShrine, &Transform), Without<Player>>,
    mut deals: MessageWriter<Deal>,
    mut sfx: MessageWriter<SfxAt>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (mut s, tf) in &mut q {
        if s.done {
            continue;
        }
        // only astronauts standing charge a ring: not a Beacon rolling through it (L19)
        let inside = || squad.iter().filter(|(at, ps, ..)| !ps.dead && in_the_ring(tf, at));
        // Charging scales with how many astronauts are standing in it — a stand-still
        // objective is exactly where co-op should reward converging.
        let n = inside().count();
        if n > 0 {
            s.progress += dt / RING_SECS * n as f32;
        } else {
            s.progress = (s.progress - dt / (RING_SECS * 2.0)).max(0.0);
        }
        if s.progress < 1.0 {
            continue;
        }
        s.done = true;
        run.shrines_charged += 1;
        let mut mine = false;
        for (_, _, id, local) in inside() {
            deals.write(Deal { to: id.0, what: Owed::Blessing, from: id.0 });
            mine |= local;
        }
        // (his own rings in his ears, as his cards come up)
        if !mine {
            sfx.write(SfxAt::new(Sfx::Shrine, tf.translation));
        }
    }
}

/// Is he standing in this ring?
pub fn in_the_ring(ring: &Transform, he: &Transform) -> bool {
    ring.translation.distance(he.translation) < RING_RADIUS
}

/// What the next chest costs him.
pub fn chest_price(opened: u32, discount: f32) -> u64 {
    (CHEST_BASE_COST as f32 * CHEST_COST_GROWTH.powi(opened as i32) * (1.0 - discount)).round() as u64
}

/// The nearest thing within reach: what it says, and what USE does to it. Every machine, for the
/// man who sits at it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn interact_system(
    mut commands: Commands,
    (acts, time, played, role): (Res<Acts>, Res<Time<Real>>, Res<Time>, Res<NetRole>),
    (mut prompt, mut thumb): (ResMut<InteractPrompt>, ResMut<door::Thumb>),
    mut run: ResMut<RunState>,
    mut save: ResMut<MetaSave>,
    mut table: Table,
    mut me: Query<(&Transform, &PlayerId, &InputIntent, &mut PlayerState, &Player), With<LocalPlayer>>,
    bodies: Query<(), With<Player>>,
    mut q: Query<(Entity, &Thing, &mut Interactable, &Transform, Has<MimicDisguise>, Option<&Asked>), Without<Player>>,
    (mut uses, mut touched, mut asks): (MessageWriter<Use>, MessageWriter<crate::camp::Touched>, MessageWriter<crate::camp::door::Asks>),
    mut sfx: MessageWriter<SfxMsg>,
    mut banners: MessageWriter<BannerMsg>,
    particles: Option<Res<ParticleAssets>>,
    camp: (Res<crate::camp::Bent>, Res<crate::camp::Host>, Option<Res<crate::camp::view::Lens>>, Res<crate::camp::door::Ready>),
) {
    let Ok((ptf, id, intent, mut ps, body)) = me.single_mut() else { return };
    let (bent, host, lens, ready) = camp;
    // (a bell that is let go of begins again)
    let held = std::mem::take(&mut thumb.0);
    // a Beacon can't open, buy or teleport (§11: the downed wait for a teammate). And whoever sits
    // has his hands in his lap, or on the glass (`camp`)
    if ps.dead || body.sat || bent.0.is_some() {
        prompt.0 = if ps.dead { None } else { crate::camp::view::meanwhile(body, bent.0, crate::camp::pictures(&save), lens.as_deref()) };
        return;
    }
    let mut rng = rand::thread_rng();
    let now = time.elapsed_secs();
    let squad = *role == NetRole::Client || bodies.iter().count() > 1;

    // (at the camp everything stands within arm's reach of something else)
    let at_the_camp = run.stage == crate::content::journey::CAMP;
    let reach = if at_the_camp { crate::camp::REACH } else { INTERACT_RANGE + 1.5 };
    let nearest = q
        .iter()
        .filter(|(_, _, i, _, _, asked)| !i.used && asked.is_none_or(|a| now - a.0 > ASK_AGAIN))
        // (what there is nothing to be done with is not offered)
        .filter(|(_, _, i, ..)| match i.kind {
            InteractKind::Camp(place) => crate::camp::offers(place, &save, host.0),
            _ => true,
        })
        .map(|(e, _, _, tf, ..)| (e, tf.translation.distance(ptf.translation)))
        .filter(|(_, d)| *d < reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((entity, thing, mut inter, tf, mimic, _)) = nearest.and_then(|(e, _)| q.get_mut(e).ok()) else {
        prompt.0 = None;
        return;
    };

    let cost_now = chest_price(run.chest_opens, ps.stats.chest_discount);
    let line = match inter.kind {
        InteractKind::Chest if squad => format!("[use] Open chest for everybody ({cost_now} gold)"),
        InteractKind::Chest => format!("[use] Open chest ({cost_now} gold)"),
        InteractKind::ShadyGuy => "[use] Talk to the Shady Guy".into(),
        InteractKind::GreedShrine => "[use] Greed Shrine (+difficulty, +luck)".into(),
        InteractKind::MagnetShrine => "[use] Magnet Shrine (vacuum the planet)".into(),
        InteractKind::Moai => "[use] Consult the Moai".into(),
        InteractKind::Microwave => {
            if ps.free_microwave > 0 {
                "[use] Microwave (duplicate an item: FREE, Tome of Duplication)".into()
            } else if !run.microwave_used {
                "[use] Microwave (duplicate an item)".into()
            } else {
                "The microwave hums, spent".into()
            }
        }
        InteractKind::Cage => "[use] Open the cage".into(),
        InteractKind::Teleporter if at_the_camp => {
            let (host, choice) = crate::camp::door::at_hand(&role, &save);
            ready.says(id.0, host, choice)
        }
        InteractKind::Teleporter if squad => "[use] Take everybody through the door".into(),
        InteractKind::Teleporter => "[use] Go through the door".into(),
        InteractKind::RewardChest => "[use] Open the miniboss cache (free)".into(),
        InteractKind::Bell => "[use] Ring the bell (hold)".into(),
        InteractKind::Hoard => format!("[use] Open his chest ({})", run.hoard.map_or(1, |h| h.cards)),
        InteractKind::Camp(place) => place.says().into(),
    };
    if prompt.0.as_ref() != Some(&line) {
        prompt.0 = Some(line);
    }

    // (nobody rings by brushing past: the finger has to stay on it)
    let bell = inter.kind == InteractKind::Bell;
    if bell && (acts.held(Act::Use) || acts.just(Act::Use) || intent.interact) {
        thumb.0 = held + played.delta_secs().min(0.1);
        if held == 0.0 && thumb.0 > 0.0 {
            sfx.write(SfxMsg(Sfx::BellPush));
        }
    }
    let pressed = if bell { thumb.0 >= door::HOLD } else { acts.just(Act::Use) || intent.interact };
    if !pressed {
        return;
    }

    // The squad's: he has his hand on it, and hears it at once. What comes of it the host says.
    let mut ask = |sound: Sfx, paid: u64| {
        uses.write(Use { by: id.0, thing: *thing, paid });
        // (it may be gone by the time this is written on it: the squad has more than one hand)
        commands.entity(entity).try_insert(Asked(now));
        sfx.write(SfxMsg(sound));
    };
    match inter.kind {
        InteractKind::GreedShrine | InteractKind::MagnetShrine => ask(Sfx::Shrine, 0),
        InteractKind::RewardChest => ask(Sfx::Chest, 0),
        // (there is a chart on the inside of this one)
        InteractKind::Teleporter if at_the_camp => {
            let (host, choice) = crate::camp::door::at_hand(&role, &save);
            if ready.asks(id.0, host, choice) {
                asks.write(crate::camp::door::Asks);
            } else {
                ask(Sfx::Click, 0);
            }
        }
        InteractKind::Teleporter => ask(Sfx::Teleport, 0),
        InteractKind::Hoard => ask(Sfx::Chest, 0),
        InteractKind::Camp(place) => {
            touched.write(crate::camp::Touched(place));
            // (his friends see it shake)
            if place == crate::camp::Place::Mast {
                ask(Sfx::Clang, 0);
            }
        }
        InteractKind::Bell => {
            thumb.0 = 0.0;
            ask(Sfx::Doorbell, 0);
        }
        InteractKind::Chest => {
            if ps.gold < cost_now {
                banners.write(BannerMsg("NOT ENOUGH GOLD".into()));
                sfx.write(SfxMsg(Sfx::Deny));
                return;
            }
            if mimic {
                // Greed, punished (§9): trying the lid pays the price into its mouth. It
                // springs (`bestiary::mimic_spring`); kill it and the payer gets it back.
                ps.gold -= cost_now;
                ask(Sfx::Open, cost_now);
                return;
            }
            // §11: whoever opens it has the luck
            let luck = ps.stats.luck + if squad { CHEST_OPENER_LUCK } else { 0.0 };
            let item = *inter.chest_item.get_or_insert_with(|| roll_item(&ps, luck, &mut rng));
            // A chest that rolled an item it can no longer deal (capped since, or banished)
            // rolls again rather than offering a dead card.
            let item = if crate::run::item_available(&ps, item.0) {
                item
            } else {
                let fresh = roll_item(&ps, luck, &mut rng);
                inter.chest_item = Some(fresh);
                fresh
            };
            *table.chest = ChestPanel { open: true, item: Some(item), cost: cost_now, chest: Some(entity), thing: Some(*thing) };
            *table.phase = RunPhase::Modal;
            sfx.write(SfxMsg(Sfx::Chest));
        }
        InteractKind::ShadyGuy => {
            *table.shop = ShopPanel { open: true, vendor: Some(entity), offers: inter.stock.clone() };
            *table.phase = RunPhase::Modal;
            sfx.write(SfxMsg(Sfx::Open));
        }
        InteractKind::Moai => {
            inter.used = true;
            table.lay("THE MOAI SPEAKS", item_hand(&ps, ps.stats.luck + 0.15, 3, &mut rng));
            sfx.write(SfxMsg(Sfx::Shrine));
        }
        InteractKind::Microwave => {
            // The stage's own use, or a free one from Tome of Duplication (§7 "one free use
            // per stage"). The free one goes first: P16 puts a Gold price (Salvage-discounted
            // like chests) on the stage's own, and a free use is the one worth spending.
            let free = ps.free_microwave > 0;
            if (run.microwave_used && !free) || ps.items.is_empty() {
                return;
            }
            // §7: a duplicate comes out one grade below the best copy held (never under the
            // item's native grade) — unless Tome of Duplication's later ranks keep it whole.
            // P16 adds the gamble and the Gold price.
            let keep = ps.stats.dupe_keep_grade.clamp(0.0, 1.0) as f64;
            let mut owned: Vec<(ItemKind, Rarity)> = ps
                .items
                .iter()
                .filter(|s| crate::run::item_available(&ps, s.kind))
                .map(|s| {
                    let steps = u32::from(!rng.gen_bool(keep));
                    (s.kind, s.best().step_down(steps, s.kind.def().rarity))
                })
                .collect();
            owned.shuffle(&mut rng);
            let opts: Vec<UpgradeOption> =
                owned.into_iter().take(3).map(|(k, g)| UpgradeOption::ItemUp(k, g)).collect();
            if opts.is_empty() {
                // nothing to put in: the use is not spent
                banners.write(BannerMsg("NOTHING FITS IN THE MICROWAVE".into()));
                sfx.write(SfxMsg(Sfx::Deny));
                return;
            }
            if free {
                ps.free_microwave -= 1;
            } else {
                run.microwave_used = true;
            }
            table.lay("MICROWAVE: DUPLICATE", opts);
            sfx.write(SfxMsg(Sfx::Open));
        }
        InteractKind::Cage => {
            inter.used = true;
            save.counters.chimp_freed = true;
            // the suit inside joins the wardrobe when the run is banked (quest Cold Case)
            banners.write(BannerMsg("THE CAGE IS OPEN. INSIDE: AN EMPTY SUIT, STILL WARM.".into()));
            sfx.write(SfxMsg(Sfx::LevelUp));
            if let Some(pa) = &particles {
                fx::burst(&mut commands, pa, tf.translation, tf.translation.normalize_or_zero(), Pcolor::Gold, 24, 8.0);
            }
        }
    }
}

/// HOST: what the squad's hands on things come to. The first one counts.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn resolve_uses(
    mut commands: Commands,
    mut uses: MessageReader<Use>,
    mut run: ResMut<RunState>,
    save: Res<MetaSave>,
    mut pending: ResMut<crate::director::PendingStage>,
    mut things: Query<(Entity, &Thing, &mut Interactable, &Transform, Has<MimicDisguise>), Without<Player>>,
    mut squad: Query<(Entity, &PlayerId, &Transform, &mut PlayerState, Has<LocalPlayer>), With<Player>>,
    mut loot: Query<(Entity, &mut Pickup)>,
    mut deals: MessageWriter<Deal>,
    mut refunds: MessageWriter<RefundMsg>,
    (mut sfx, mut sfx_at): (MessageWriter<SfxMsg>, MessageWriter<SfxAt>),
    (mut word, mut ready): (MessageWriter<Everybody>, ResMut<crate::camp::door::Ready>),
) {
    for u in uses.read() {
        let Some((body, stood, up, mine)) = squad.iter().find(|(_, id, ..)| id.0 == u.by).map(|(e, _, tf, ps, l)| (e, tf.translation, !ps.dead, l)) else { continue };
        let everybody: Vec<u8> = squad.iter().map(|(_, id, ..)| id.0).collect();
        let mut deal = |what: Owed, to: &dyn Fn(u8) -> bool| {
            for to in everybody.iter().copied().filter(|id| to(*id)) {
                deals.write(Deal { to, what, from: u.by });
            }
        };
        let found = things.iter_mut().find(|(_, t, ..)| **t == u.thing);
        let Some((e, _, mut it, at, mimic)) = found.filter(|(_, _, it, ..)| !it.used) else {
            // Somebody was quicker. If it was a chest, then it is worth what he paid for it all
            // the same: he has his card. Only a Mimic can eat but once.
            if u.paid > 0 && !things.iter().any(|(_, t, _, _, mimic)| *t == u.thing && !mimic) {
                refunds.write(RefundMsg { payer: body, gold: u.paid, pos: stood });
            }
            continue;
        };
        // (whoever did it has heard it already)
        let mut heard = |sound: Sfx| {
            if !mine {
                sfx_at.write(SfxAt::new(sound, at.translation));
            }
        };
        match it.kind {
            InteractKind::Chest if mimic => {
                commands.entity(e).insert(MimicSprung { payer: body, paid: u.paid });
            }
            // He had it open when he took it, wherever he has been walked to since.
            InteractKind::Chest => {
                run.chest_opens += 1;
                run.chests_opened += 1;
                heard(Sfx::Chest);
                deal(Owed::Share, &|id| id != u.by);
            }
            _ if !up => continue,
            InteractKind::GreedShrine => {
                run.greed_stacks += 1;
                // the others fold it into their own, when they hear of it
                for (.., mut ps, local) in &mut squad {
                    if local {
                        ps.recompute_stats(&save, run.greed_stacks);
                    }
                }
                heard(Sfx::Shrine);
                deal(Owed::Greed, &|_| true);
            }
            InteractKind::MagnetShrine => {
                // home to him along the ground, all of it: a river, on every machine
                for (e, mut p) in &mut loot {
                    p.call_home();
                    p.target = Some(body);
                    commands.entity(e).try_insert(HorizonBound(u.by));
                }
                heard(Sfx::Shrine);
                deal(Owed::Magnet, &|_| true);
            }
            InteractKind::RewardChest => {
                // Clearing the field is what takes the chest away (`sync_reward_cache`), here
                // and on every joiner's machine.
                run.reward_chest = None;
                run.chests_opened += 1;
                heard(Sfx::Chest);
                deal(Owed::Cache, &|_| true);
            }
            // (he is ready, and it stays where it is: `camp::door`)
            InteractKind::Teleporter if run.stage == crate::content::journey::CAMP => {
                ready.hand(u.by);
                continue;
            }
            InteractKind::Teleporter => {
                // everybody goes, whoever is standing and whoever is not
                pending.0 = Some(door::leads_to(run.stage, save.counters.way_is_open()));
                if !mine {
                    sfx.write(SfxMsg(Sfx::Teleport));
                }
            }
            // (the two notes everybody hears for himself, where he is: `door::rings`)
            InteractKind::Bell => {
                run.rung = Some(door::Rung { by: u.by, ago: 0.0 });
                if everybody.len() > 1 {
                    word.write(Everybody::hears(format!("P{} IS AT THE DOOR", u.by + 1)));
                }
            }
            InteractKind::Hoard => {
                let cards = run.hoard.take().map_or(1, |h| h.cards);
                run.chests_opened += 1;
                heard(Sfx::Chest);
                deal(Owed::Hoard(cards), &|_| true);
            }
            // (it stands there for the next one)
            InteractKind::Camp(place) => {
                if place == crate::camp::Place::Mast {
                    heard(Sfx::Clang);
                    deal(Owed::Knock, &|id| id != u.by);
                }
                continue;
            }
            // his own business: nobody asks
            InteractKind::ShadyGuy | InteractKind::Moai | InteractKind::Microwave | InteractKind::Cage => continue,
        }
        it.used = true;
        info!("USE {:?} by player {} (paid {})", it.kind, u.by, u.paid);
    }
}

/// Every machine: what has been dealt to the man who sits at it, and what the others have been
/// up to.
pub fn take_deals(
    mut deals: MessageReader<Deal>,
    mut hands: ResMut<Hands>,
    me: Query<&PlayerId, With<LocalPlayer>>,
    mut banners: MessageWriter<BannerMsg>,
) {
    let Ok(me) = me.single() else { return };
    for d in deals.read().filter(|d| d.to == me.0) {
        let who = (d.from != me.0).then(|| format!("P{}", d.from + 1));
        let line = match (d.what, who) {
            (Owed::Share, _) => {
                hands.shares.push(d.from);
                continue;
            }
            // (that is for the mast: `camp`)
            (Owed::Knock, _) => continue,
            (Owed::Blessing, _) => Some("SHRINE CHARGED".into()),
            (Owed::Cache, who) => who.map(|p| format!("{p} OPENED THE CACHE: EVERYBODY PICKS ONE")),
            (Owed::Greed, None) => Some("GREED: +12% DIFFICULTY, +8% LUCK".into()),
            (Owed::Greed, Some(p)) => Some(format!("{p} WAS GREEDY: +12% DIFFICULTY, +8% LUCK")),
            (Owed::Hoard(_), who) => who.map(|p| format!("{p} OPENED HIS CHEST: EVERYBODY PICKS")),
            (Owed::Magnet, None) => Some("THE PLANET GIVES".into()),
            (Owed::Magnet, Some(p)) => Some(format!("THE PLANET GIVES TO {p}")),
        };
        match d.what {
            Owed::Blessing | Owed::Cache => hands.picks.push_back(d.what),
            // (one after the other)
            Owed::Hoard(n) => hands.picks.extend((0..n).map(|_| d.what)),
            _ => {}
        }
        if let Some(line) = line {
            banners.write(BannerMsg(line));
        }
    }
}

/// Every machine: whoever goes down has nothing in his hands any more (§11: the downed wait for a
/// teammate, and he has to see how long he has got). The chest or the coat he was bent over is
/// shut; a hand of cards is put aside as it lies, and he finds the same ones when he is back on
/// his feet ([`open_hands`], `director::levelup_trigger`). The menu shuts as he falls, and only
/// then: he may want it while he lies there.
pub fn let_go(mut hands: ResMut<Hands>, mut table: Table, me: Query<&PlayerState, With<LocalPlayer>>, mut lay: Local<bool>) {
    let down = me.single().is_ok_and(|ps| ps.dead);
    let falls = down & !std::mem::replace(&mut *lay, down);
    if down && (matches!(*table.phase, RunPhase::LevelUp | RunPhase::Modal) || (falls && *table.phase == RunPhase::Paused)) {
        table.step_back();
        let aside = hands.gather(&mut table.hand);
        *hands = aside;
        *table.phase = RunPhase::Playing;
    }
}

/// Every machine: whatever he may pick from is laid out once he is on his feet with nothing else
/// in front of him, and rolled then, from the sheet he has by then.
pub fn open_hands(
    mut hands: ResMut<Hands>,
    mut table: Table,
    me: Query<&PlayerState, With<LocalPlayer>>,
    mut sfx: MessageWriter<SfxMsg>,
) {
    let Ok(ps) = me.single() else { return };
    // (a level-up he had to put down again comes first: it is lying there)
    if *table.phase != RunPhase::Playing || ps.dead || table.hand.set_aside() {
        return;
    }
    if let Some((title, options)) = hands.laid.take() {
        table.lay(&title, options);
        return;
    }
    if hands.picks.is_empty() {
        return;
    }
    let mut rng = rand::thread_rng();
    match hands.picks.pop_front() {
        Some(Owed::Cache) => table.lay("MINIBOSS CACHE", reward_cache_options(ps, &mut rng)),
        Some(Owed::Hoard(n)) => {
            let left = hands.picks.iter().take_while(|o| matches!(o, Owed::Hoard(_))).count() as u8;
            let title = if n > 1 { format!("HIS CHEST: {} OF {n}", n - left.min(n - 1)) } else { "HIS CHEST".into() };
            table.lay(&title, reward_cache_options(ps, &mut rng));
        }
        _ => {
            table.lay("SHRINE BLESSING", item_hand(ps, ps.stats.luck + 0.3, 3, &mut rng));
            sfx.write(SfxMsg(Sfx::Shrine));
        }
    }
}

/// The game's own systems on a bare table: whatever he was bent over when he went down is out of
/// his hands at once, and what was his lies there again, the same cards, when he is up.
pub fn self_check() -> Result<(), String> {
    use bevy::ecs::{message::Messages, system::RunSystemOnce};
    use crate::content::{characters::SuitKind, planets::PlanetKind};
    let save = MetaSave::default();
    let bare = |sheet: PlayerState| {
        let mut w = World::new();
        w.init_resource::<RunPhase>();
        w.init_resource::<ChoicePanel>();
        w.init_resource::<ChestPanel>();
        w.init_resource::<ShopPanel>();
        w.init_resource::<Hands>();
        w.init_resource::<Messages<SfxMsg>>();
        w.insert_resource(RunState::new(SuitKind::Buzz, PlanetKind::Moon, &save));
        w.insert_resource(save.clone());
        let me = w.spawn((sheet, LocalPlayer)).id();
        (w, me)
    };
    let lay = |w: &mut World, me: Entity, down: bool| {
        if let Some(mut ps) = w.get_mut::<PlayerState>(me) {
            ps.dead = down;
        }
    };
    for (what, his) in [("a level-up", true), ("a blessing", true), ("a chest", false), ("the coat", false)] {
        let mut sheet = PlayerState::new(SuitKind::Buzz, &save);
        sheet.pending_levelups = (what == "a level-up") as u32;
        let (mut w, me) = bare(sheet);
        match what {
            "a level-up" => {}
            "a blessing" => w.resource_mut::<Hands>().picks.push_back(Owed::Blessing),
            "a chest" => w.resource_mut::<ChestPanel>().open = true,
            _ => w.resource_mut::<ShopPanel>().open = true,
        }
        if !his {
            w.insert_resource(RunPhase::Modal);
        }
        // a frame of it: is there anything in front of him, and which cards?
        let mut frame = |down: bool| -> Result<(bool, String), String> {
            lay(&mut w, me, down);
            w.run_system_once(let_go).map_err(|e| e.to_string())?;
            w.run_system_once(crate::director::levelup_trigger).map_err(|e| e.to_string())?;
            w.run_system_once(open_hands).map_err(|e| e.to_string())?;
            let hand = w.resource::<ChoicePanel>();
            let up = *w.resource::<RunPhase>() != RunPhase::Playing || w.resource::<ChestPanel>().open || w.resource::<ShopPanel>().open;
            Ok((up, format!("{} {:?}", hand.title, hand.options)))
        };
        let (before, down, still, after) = (frame(false)?, frame(true)?, frame(true)?, frame(false)?);
        if !before.0 || down.0 || still.0 {
            return Err(format!("{what} and a man who goes down over it: open {}, then {}, then {}", before.0, down.0, still.0));
        }
        if after.0 != his || (his && after.1 != before.1) {
            return Err(format!("{what}, once he is up again: open {}, '{}' where '{}' was", after.0, after.1, before.1));
        }
    }
    // The menu shuts over him when he falls, every time; what he opens lying there stays open.
    let (mut w, me) = bare(PlayerState::new(SuitKind::Buzz, &save));
    let go = w.register_system(let_go);
    for (i, (down, stays)) in [(false, true), (true, false), (true, true), (false, true), (true, false)].into_iter().enumerate() {
        lay(&mut w, me, down);
        w.insert_resource(RunPhase::Paused);
        w.run_system(go).map_err(|e| e.to_string())?;
        if (*w.resource::<RunPhase>() == RunPhase::Paused) != stays {
            return Err(format!("the menu and a man who falls over it, step {i}: it should {}", if stays { "stay" } else { "shut" }));
        }
    }
    Ok(())
}

/// Every machine: his part of the chests the others open goes straight onto his sheet, up or down
/// (§11: a card for everybody). There is never anything Cursed in it: that has to be asked for.
pub fn take_shares(
    mut hands: ResMut<Hands>,
    save: Res<MetaSave>,
    run: Res<RunState>,
    mut me: Query<&mut PlayerState, With<LocalPlayer>>,
    mut gifts: MessageWriter<Gift>,
    mut banners: MessageWriter<BannerMsg>,
) {
    if hands.shares.is_empty() {
        return;
    }
    let Ok(mut ps) = me.single_mut() else { return };
    let mut rng = rand::thread_rng();
    for from in std::mem::take(&mut hands.shares) {
        let (item, grade) = (0..12)
            .map(|_| roll_item(&ps, ps.stats.luck, &mut rng))
            .find(|(_, g)| *g != Rarity::Cursed)
            .unwrap_or((ItemKind::SpaceBorgar, Rarity::Common));
        let before = Box::new(ps.clone());
        ps.add_item(item, grade);
        ps.recompute_stats(&save, run.greed_stacks);
        banners.write(BannerMsg(format!("P{} OPENED A CHEST: {} FOR YOU", from + 1, item.def().name.to_uppercase())));
        gifts.write(Gift { item, grade, before });
        info!("SHARE of player {from}'s chest: {} ({grade:?})", item.def().name);
    }
}

/// Every machine: somebody else has emptied the chest he is looking into.
pub fn too_late(mut table: Table, q: Query<&Interactable>, mut banners: MessageWriter<BannerMsg>, mut sfx: MessageWriter<SfxMsg>) {
    if table.chest.open && table.chest.chest.is_some_and(|e| q.get(e).is_ok_and(|i| i.used)) {
        table.step_back();
        banners.write(BannerMsg("TOO SLOW: SOMEBODY ELSE HAS EMPTIED IT".into()));
        sfx.write(SfxMsg(Sfx::Deny));
    }
}

/// HOST: what is left of this world, looked at once everything that happened to it in a frame has
/// happened (and never while one world is being swapped for the next: the joiners never give back
/// what they have once been told is gone).
pub fn take_stock(run: Res<RunState>, mut ledger: ResMut<Ledger>, stock: Stock) {
    ledger.set_if_neq(Ledger { of: Some((run.run_seed, run.stage)), left: stock.count() });
}

/// Everything a world can run out of.
#[derive(SystemParam)]
pub struct Stock<'w, 's> {
    things: Query<'w, 's, (&'static Thing, &'static Interactable)>,
    rings: Query<'w, 's, &'static ChargeShrine>,
    pots: Query<'w, 's, &'static Pot>,
}

impl Stock<'_, '_> {
    pub fn count(&self) -> Left {
        let mut left = Left::default();
        for (thing, it) in &self.things {
            if listed(*thing, it.kind) && !it.used {
                left.fresh |= 1 << thing.0;
            }
        }
        for pot in self.pots.iter().filter(|p| !p.broken) {
            left.pots |= 1 << pot.nth;
        }
        for ring in &self.rings {
            if let Some(full) = left.rings.get_mut(ring.nth as usize) {
                *full = if ring.done { 255 } else { (ring.progress.clamp(0.0, 1.0) * 254.0) as u8 };
            }
        }
        left
    }
}

/// What the `Ledger` keeps count of: the squad's own, out of the layout. (The cache and the way
/// out come and go with `RunState`.)
pub fn listed(thing: Thing, kind: InteractKind) -> bool {
    thing.0 < Thing::CACHE.0 && matches!(kind, InteractKind::Chest | InteractKind::GreedShrine | InteractKind::MagnetShrine)
}
