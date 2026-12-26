//! A teammate's weapons, on a joiner's screen.
//!
//! The host fires for everybody, and a joiner was told only what came of it: his friend stood
//! there going through the motions, and round him things fell over. Now every teammate he draws
//! has an [`Echo`]: a stand-in for the sheet this machine does not have, put together from what
//! the host says the man carries ([`NetWeaponVis`]) and fed to the very code that fires
//! everybody's guns (`combat::weapon_fire`, and all that flies out of it). So whatever a weapon
//! looks and sounds like in its owner's hands, it does so from over here, and the next one we
//! invent needs nothing.
//!
//! It keeps no time of its own. The host counts every astronaut's volleys ([`NetVolleys`]), and an
//! echo fires when the count goes up: a friend's bell tolls when the horde flinches, and not some
//! seconds later. Where the shot goes is worked out here, from the same foes.
//!
//! It is for looking at. A hit does nothing on a joiner's machine (`combat::apply_hits` is the
//! host's), and an echo's is a star and no more (`combat::foresee_hits`): what became of it is
//! already on its way. And it is not a `PlayerState` on the entity, for the reasons at the top of
//! `remote.rs`; whoever wants to know whose shot something is asks [`Sheets`].

use crate::arsenal::WeaponProcs;
use crate::content::characters::AstronautKind;
use crate::content::items::ItemKind;
use crate::content::weapons::WeaponKind;
use crate::content::Rarity;
use crate::items::ItemProcs;
use crate::milo::ARMS;
use crate::net::{NetItemVis, PlayerVitals, ITEMVIS_JAMMED};
use crate::player::Player;
use crate::remote::RemoteAstronaut;
use crate::run::{PlayerState, WeaponInstance};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

// ─── on the wire ─────────────────────────────────────────────────────────────

/// What an astronaut carries, and what has become of it, for a machine that has no sheet of
/// his. HOST-written, only on change ([`tell`]).
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetWeaponVis {
    /// The Yo-Yo combo, whole stacks. (A joiner cannot count even his own: the host knows who
    /// got hit.)
    pub combo: u8,
    /// Slot by slot (`WeaponKind::code` + 1; 0 = nothing), so a teammate's build is in his hand
    /// and round his head on every screen.
    pub arms: [u8; ARMS],
    pub levels: [u8; ARMS],
    pub look: Look,
}

/// Whatever on a sheet shows from outside, after the items, the tomes, a sprint and a rage have all
/// had their say. In twentieths, so that a tome's +5% is exact.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    rate: u8,
    size: u8,
    speed: u8,
    lasts: u8,
    orbit: u8,
    crit: u8,
    skips: u8,
    /// Projectiles on top of a weapon's own.
    more: u8,
    /// How far off loot comes to him, in half metres.
    pull: u8,
    /// Anti-Grav Boots: off the ground, everything goes off all the way round.
    ring: bool,
    /// Aurora at a sprint: her fields swell.
    swell: bool,
}

fn part(x: f32) -> u8 {
    (x * 20.0).round().clamp(0.0, 255.0) as u8
}

fn whole(c: u8) -> f32 {
    c as f32 / 20.0
}

impl NetWeaponVis {
    pub fn of(ps: &PlayerState, procs: &WeaponProcs) -> Self {
        let s = ps.live_stats();
        let look = Look {
            rate: part(ps.attack_speed()),
            size: part(s.size),
            speed: part(s.proj_speed),
            lasts: part(s.duration),
            orbit: part(s.orbit),
            crit: part(ps.crit_chance()),
            skips: part(s.ricochet),
            more: s.projectiles.clamp(0, 255) as u8,
            pull: (ps.pickup_range() * 2.0).round().min(255.0) as u8,
            ring: ps.has_item(ItemKind::AntiGravBoots),
            swell: ps.aura_scale() > 1.0,
        };
        let mut v = Self { combo: procs.combo.floor() as u8, look, ..default() };
        for (i, w) in ps.weapons.iter().take(ARMS).enumerate() {
            v.arms[i] = w.kind.code() + 1;
            v.levels[i] = w.level.min(255) as u8;
        }
        v
    }
}

/// FULL DISCHARGE's nova and Second Astronaut's ghost are counted after the weapons themselves.
pub const NOVA: usize = ARMS;
pub const GHOST: usize = ARMS + 1;
pub const SHOTS: usize = ARMS + 2;

/// How often each of an astronaut's weapons has gone off (`WeaponProcs::volleys`), for a machine
/// that has no sheet of his. The counts run round: what matters is that they go up. The ones that
/// are always on (fields, drones, yo-yos) are not counted.
#[derive(Component, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NetVolleys(pub [u8; SHOTS]);

/// HOST: what the others have to be told of everybody's weapons.
pub fn tell(mut q: Query<(&PlayerState, &WeaponProcs, &mut NetWeaponVis, &mut NetVolleys)>) {
    for (ps, procs, mut vis, mut volleys) in &mut q {
        vis.set_if_neq(NetWeaponVis::of(ps, procs));
        volleys.set_if_neq(NetVolleys(procs.volleys));
    }
}

// ─── the stand-in ────────────────────────────────────────────────────────────

/// Volleys the host has counted and this machine has yet to show.
#[derive(Default)]
pub struct Due {
    heard: Option<[u8; SHOTS]>,
    owed: [u8; SHOTS],
}

impl Due {
    fn hear(&mut self, now: [u8; SHOTS]) {
        let was = self.heard.replace(now).unwrap_or(now);
        for ((owed, now), was) in self.owed.iter_mut().zip(now).zip(was) {
            let n = now.wrapping_sub(was);
            // (more than a dozen at once is not news, it is a new world counting from nothing)
            if n <= 12 {
                // a gun that fires faster than the wire can say so is caught up with, up to a point
                *owed = (*owed + n).min(3);
            }
        }
    }

    /// Has this one gone off? Once for each time that it has.
    pub fn take(&mut self, slot: usize) -> bool {
        let Some(owed) = self.owed.get_mut(slot).filter(|o| **o > 0) else { return false };
        *owed -= 1;
        true
    }
}

/// CLIENT: a teammate's sheet, as far as his weapons go. On the entity that is his body here.
#[derive(Component)]
pub struct Echo {
    pub dir: Vec3,
    pub facing: Vec3,
    pub sheet: PlayerState,
    pub procs: ItemProcs,
    pub wprocs: WeaponProcs,
    pub due: Due,
    /// How far off loot comes to him (metres).
    pub pull: f32,
    /// What the sheet was made from: the weapons, and the ghost's (as in `NetItemVis`).
    from: Option<(NetWeaponVis, u8)>,
}

impl Echo {
    fn new(hero: AstronautKind) -> Self {
        let mut sheet = PlayerState::new(hero, &crate::save::MetaSave::default());
        // what a hero does by the clock comes over the wire already worked out
        sheet.reticle_timer = f32::MAX;
        sheet.weapons.clear();
        Self {
            dir: Vec3::Y,
            facing: Vec3::NEG_Z,
            sheet,
            procs: ItemProcs::default(),
            wprocs: WeaponProcs::default(),
            due: Due::default(),
            pull: 0.0,
            from: None,
        }
    }

    fn follow(&mut self, body: &RemoteAstronaut, guns: &NetWeaponVis, volleys: &NetVolleys, items: &NetItemVis, vitals: &PlayerVitals) {
        (self.dir, self.facing) = (body.dir, body.facing);
        (self.sheet.character, self.sheet.worn) = (body.hero, body.worn);
        self.sheet.airborne = !body.grounded;
        self.sheet.dead = vitals.down;
        // (an Overheat that has jammed takes his fields with it)
        self.procs.jam = if items.flags & ITEMVIS_JAMMED != 0 { 1.0 } else { 0.0 };
        self.due.hear(volleys.0);
        if self.from != Some((*guns, items.ghost)) {
            self.dress(guns, items.ghost);
        }
    }

    /// Make the sheet out of what is told of the real one.
    fn dress(&mut self, guns: &NetWeaponVis, ghost: u8) {
        self.from = Some((*guns, ghost));
        let (l, ps) = (guns.look, &mut self.sheet);
        let s = &mut ps.stats;
        s.attack_speed = whole(l.rate);
        s.size = whole(l.size);
        s.proj_speed = whole(l.speed);
        s.duration = whole(l.lasts);
        s.orbit = whole(l.orbit);
        s.crit_chance = whole(l.crit);
        s.ricochet = whole(l.skips);
        s.projectiles = l.more as i32;
        ps.fast_move = l.swell;
        ps.items.clear();
        if l.ring {
            ps.add_item(ItemKind::AntiGravBoots, Rarity::Common);
        }
        ps.ghost_weapon = ghost.checked_sub(1).and_then(WeaponKind::from_code);
        if ps.ghost_weapon.is_some() {
            ps.add_item(ItemKind::SecondAstronaut, Rarity::Common);
        }
        self.wprocs.combo = guns.combo as f32;
        self.pull = l.pull as f32 / 2.0;
        let had = std::mem::take(&mut ps.weapons);
        ps.weapons = guns
            .arms
            .iter()
            .zip(guns.levels)
            .filter_map(|(code, level)| Some((WeaponKind::from_code(code.checked_sub(1)?)?, level)))
            .map(|(kind, level)| WeaponInstance {
                kind,
                level: level.max(1) as u32,
                cd: had.iter().find(|w| w.kind == kind).map_or(0.0, |w| w.cd),
            })
            .collect();
    }
}

/// CLIENT: keep every teammate's stand-in up to date, once his body has moved.
#[allow(clippy::type_complexity)]
pub fn keep(
    mut commands: Commands,
    mut q: Query<(Entity, &RemoteAstronaut, &NetWeaponVis, &NetVolleys, &NetItemVis, &PlayerVitals, Option<&mut Echo>)>,
) {
    for (e, body, guns, volleys, items, vitals, echo) in &mut q {
        if let Some(mut echo) = echo {
            echo.follow(body, guns, volleys, items, vitals);
        } else {
            let mut echo = Echo::new(body.hero);
            echo.follow(body, guns, volleys, items, vitals);
            commands.entity(e).try_insert(echo);
        }
    }
}

/// Whose shot is this? The way he stands and the sheet behind it: an astronaut's own, or an
/// echo's.
#[derive(SystemParam)]
pub struct Sheets<'w, 's> {
    men: Query<'w, 's, (&'static Player, &'static PlayerState)>,
    echoes: Query<'w, 's, &'static Echo>,
}

impl Sheets<'_, '_> {
    pub fn get(&self, who: Entity) -> Option<(Vec3, &PlayerState)> {
        let echo = || self.echoes.get(who).ok().map(|e| (e.dir, &e.sheet));
        self.men.get(who).ok().map(|(p, ps)| (p.dir, ps)).or_else(echo)
    }

    /// A teammate's, on a joiner's machine.
    pub fn echo(&self, who: Entity) -> bool {
        self.echoes.contains(who)
    }
}

// ─── the rules ───────────────────────────────────────────────────────────────

/// What is told of a sheet is enough to fire its weapons by, and every volley is shown once.
pub fn self_check() -> Result<(), String> {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    let save = crate::save::MetaSave::default();
    let mut rng = StdRng::seed_from_u64(21);
    let all: Vec<WeaponKind> = (0..u8::MAX).filter_map(WeaponKind::from_code).collect();
    for n in 0..300 {
        let hero = AstronautKind::ALL[n % AstronautKind::ALL.len()];
        let mut ps = PlayerState::new(hero, &save);
        ps.weapons = all
            .iter()
            .skip(n % all.len())
            .take(1 + n % ARMS)
            .map(|&kind| WeaponInstance { kind, level: rng.gen_range(1..=crate::config::MAX_WEAPON_LEVEL), cd: 0.0 })
            .collect();
        let s = &mut ps.stats;
        s.attack_speed = rng.gen_range(0.3..6.0);
        s.size = rng.gen_range(0.5..4.0);
        s.proj_speed = rng.gen_range(0.5..3.0);
        s.duration = rng.gen_range(0.5..3.0);
        s.orbit = rng.gen_range(1.0..2.5);
        s.ricochet = rng.gen_range(0.0..1.0);
        s.crit_chance = rng.gen_range(0.0..2.0);
        s.projectiles = rng.gen_range(-1..7);
        (ps.fast_move, ps.reticle_timer, ps.frenzy_timer) = (n % 2 == 0, [0.1, 2.0][n % 2], [0.0, 1.5][n % 2]);
        if n % 3 == 0 {
            // (on his last breath, with everything he has worth a third more)
            ps.add_item(ItemKind::WidowsRing, Rarity::Cursed);
            ps.hp = 1.0;
        }
        let procs = WeaponProcs { combo: rng.gen_range(0.0..crate::config::YOYO_COMBO_MAX), ..default() };
        let mut echo = Echo::new(AstronautKind::ALL[0]);
        echo.sheet.character = hero;
        echo.dress(&NetWeaponVis::of(&ps, &procs), 0);
        let his = &echo.sheet;
        if his.weapons.len() != ps.weapons.len() {
            return Err(format!("{hero:?}: {} weapons came over as {}", ps.weapons.len(), his.weapons.len()));
        }
        let (a, b) = (ps.live_stats(), his.live_stats());
        for (what, a, b) in [
            ("rate", ps.attack_speed(), his.attack_speed()),
            ("crit", ps.crit_chance(), his.crit_chance()),
            ("fields", ps.aura_scale(), his.aura_scale()),
            ("speed", a.proj_speed, b.proj_speed),
            ("time in the air", a.duration, b.duration),
            ("orbit", a.orbit, b.orbit),
            ("skips", a.ricochet, b.ricochet),
        ] {
            if (a - b).abs() > 0.026 {
                return Err(format!("{hero:?}: {what} {a:.3} came over as {b:.3}"));
            }
        }
        for (w, v) in ps.weapons.iter().zip(&his.weapons) {
            let ((_, count, size), (_, count2, size2)) = (crate::combat::weapon_numbers(&ps, &a, w), crate::combat::weapon_numbers(his, &b, v));
            if w.kind != v.kind || count != count2 || (size - size2).abs() > 0.08 * size {
                return Err(format!("{:?} {}: {count} of size {size:.2} came over as {:?}, {count2} of size {size2:.2}", w.kind, w.level, v.kind));
            }
        }
    }

    let mut due = Due::default();
    let at = |due: &mut Due, n: u8| {
        let mut c = [0; SHOTS];
        c[2] = n;
        due.hear(c);
        (0..9).filter(|_| due.take(2)).count()
    };
    // he comes in on the 254th; then one, none, two (past the end of the count), a dozen, a new world, one
    let seen: Vec<usize> = [254, 255, 255, 1, 13, 0, 1].into_iter().map(|n| at(&mut due, n)).collect();
    if seen != [0, 1, 0, 2, 3, 0, 1] {
        return Err(format!("volleys were shown {seen:?} times"));
    }
    Ok(())
}
