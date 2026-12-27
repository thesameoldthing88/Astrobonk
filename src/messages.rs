//! Cross-module messages (Bevy 0.18 Message API).

use crate::content::enemies::{BossKind, EnemyKind};
use crate::content::weapons::WeaponKind;
use crate::met::Who;
use bevy::prelude::*;

/// Damage dealt to an enemy-side entity (enemies, bosses, pots). `amount` is final.
#[derive(Message)]
pub struct HitMsg {
    /// The astronaut that dealt this hit; `None` = world/environment (e.g. comet cash-out).
    /// Makes cryo-slow and lifesteal resolve against the actual SHOOTER rather than
    /// whichever player a `.single()` happened to return.
    pub source: Option<Entity>,
    pub target: Entity,
    pub amount: f32,
    pub crit: bool,
    pub knock: Vec3,
    /// What dealt it: a weapon, a thorns reflection, or anything else (items, techs, the
    /// comet, set-pieces). A weapon's family drives the §11 duo combos (`duos::DuoLedger`),
    /// and what a hit DOES beyond damage keys off the weapon (`HitMsg::weapon`) — a
    /// Whoopee's stun, a bell's mark, a cryo vent's own slow, the §13 hitstop's evolved bonus.
    pub by: HitBy,
}

impl HitMsg {
    /// The weapon that dealt this hit, if a weapon did.
    pub fn weapon(&self) -> Option<WeaponKind> {
        match self.by {
            HitBy::Weapon(w) => Some(w),
            _ => None,
        }
    }

    /// Whose bonk it is if this is the end of somebody: whoever struck the blow, or brought it about.
    pub fn credit(&self) -> Option<Entity> {
        match self.by {
            HitBy::Deed(who) => Some(who),
            _ => self.source,
        }
    }
}

/// Attribution for a `HitMsg`, beyond the astronaut in `source`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum HitBy {
    Weapon(WeaponKind),
    /// Thorns reflecting an enemy's hit back at it (`combat::apply_player_hits`).
    Thorns,
    /// Something this astronaut brought about that is no blow of his: the Comet Combo, a duo that
    /// shatters. `source` is nobody then, so it does nothing that a blow of his would (no lifesteal,
    /// no hitstop); whoever it was the end of is his bonk all the same ([`HitMsg::credit`]).
    Deed(Entity),
    /// Items, movement techs, co-op set-pieces, the world, dev/test kills.
    #[default]
    Other,
}

/// Player took a hit (pre-mitigation).
#[derive(Message)]
pub struct PlayerHitMsg {
    /// WHICH astronaut got hit. Required rather than Option: in co-op an unaddressed
    /// player hit has no sane fallback, and making it mandatory forces every writer to
    /// answer the question instead of silently damaging whoever `.single()` returned.
    pub victim: Entity,
    pub amount: f32,
    pub from: Vec3,
    pub attacker: Option<Entity>,
    /// Whose blow it is: who got him, if it was the last one. Everybody who knows says so, for the
    /// `attacker` may be gone by the time it is asked (a Sunskimmer is, whenever it hits), and a
    /// shot and a circle on the ground outlive whoever made them (`met::Whose`).
    pub who: Option<Who>,
}

/// Something enemy-side died.
#[derive(Message)]
pub struct KillMsg {
    pub pos: Vec3,
    pub dir: Vec3,
    /// Nobody of the horde: a pot, or a piece of somebody (a helmet off the Craterpillar's string).
    pub kind: Option<EnemyKind>,
    /// Which of the bosses, if it is one. His `kind` says nothing about him, but that somebody
    /// bonked him: he who has none went by himself ([`Self::in_peace`]).
    pub boss: Option<BossKind>,
    /// An elite of the horde, a miniboss or the stage boss (they share the elite loot).
    pub elite: bool,
    pub xp: f32,
    pub is_boss: bool,
    /// A miniboss (a `Boss` that is not the stage boss) — `elite` is set for it too.
    pub is_miniboss: bool,
    pub is_pot: bool,
    /// An affixed elite's Glitched affixes (§9, P10; empty for everything else) — they
    /// shape its loot and what it leaves behind (`affixes::affix_deaths`).
    pub affixes: crate::content::enemies::AffixSet,
    /// The astronaut whose bonk it is, if it is anybody's ([`HitMsg::credit`]; §11: a Legendary
    /// elite drop goes to the killing blow).
    pub by: Option<Entity>,
}

impl KillMsg {
    /// Who it was. A pot is nobody.
    pub fn who(&self) -> Option<Who> {
        self.boss.map(Who::Boss).or(self.kind.map(Who::Enemy))
    }

    /// Nobody has bonked him. He has been told that he can stop now.
    pub fn in_peace(&self) -> bool {
        self.boss.is_some() && self.kind.is_none()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NumKind {
    Hit,
    Crit,
    Heal,
    Dodge,
    /// An Aegis Drone's shield took the hit (§9).
    Block,
    /// A Nightborne elite in the day: nothing lands (§9, P10).
    Immune,
}

/// Floating combat text request.
#[derive(Message)]
pub struct NumberMsg {
    pub pos: Vec3,
    pub amount: f32,
    pub kind: NumKind,
}

/// One-line announcement across the top of the HUD, on this machine and no other.
#[derive(Message)]
pub struct BannerMsg(pub String);

/// Something for the whole squad, whoever worked it out: a line across everybody's helmet, a jolt
/// through everybody's ground (`config::SHAKE_*`), or both. The host writes it and every machine
/// takes it in (`guests::take_word`). Whatever happens to the world, and not to one man, is said
/// with this and not with a `BannerMsg`.
#[derive(Message, Clone, Debug, Default, PartialEq)]
pub struct Everybody {
    pub line: Option<String>,
    pub jolt: f32,
}

impl Everybody {
    pub fn hears(line: impl Into<String>) -> Self {
        Self { line: Some(line.into()), jolt: 0.0 }
    }

    pub fn feels(jolt: f32) -> Self {
        Self { line: None, jolt }
    }

    pub fn and_feels(self, jolt: f32) -> Self {
        Self { jolt, ..self }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    Hit,
    Crit,
    Hurt,
    Pickup,
    Coin,
    LevelUp,
    Chest,
    Evolve,
    BossRoar,
    Click,
    Pot,
    Teleport,
    Shrine,
    Slide,
    Bhop,
    Comet,
    // ---- §4 movement techs ----
    Slam,
    Grind,
    Blink,
    Flashlight,
    // ---- §8 world gimmicks ----
    Thorns,
    Spore,
    SporePop,
    // ---- §6 Tier-1 weapons ----
    Toll,
    Whoopee,
    Splat,
    Discharge,
    // ---- §9 new enemies (P08) ----
    /// A Sunskimmer commits to its dive.
    Whine,
    /// A chest turns out to be a Mimic.
    Chomp,
    /// A Beacon Tick plants its tracker.
    Tag,
    // ---- P22: the sounds the game never had (`sfx.rs` has a row for every code) ----
    /// Something small comes apart. `audio::hear_the_fallen` plays it, sized to the enemy.
    Kill,
    /// An elite or a miniboss does.
    BigKill,
    /// The signature by itself: a head on glass. For anything that ought to be a joke.
    Bonk,
    /// A boot in regolith, a jump, both boots landing.
    Step,
    Jump,
    Land,
    /// The clock runs out and The Static finds you.
    StaticRise,
    /// A boss crests the horizon (`BossRoar` is the short one it attacks with).
    BossArrive,
    /// The stage boss goes down.
    BossDown,
    /// What a chest held becomes yours (`Chest` is the lid, and the waiting).
    ChestPop,
    /// Food, a mended suit.
    Heal,
    /// The tape runs backwards: what The Static does instead of killing him.
    Rewind,
    /// Air going past: a dash, a dive, a long fall.
    Whoosh,
    /// A planet done with (`music::conduct` plays both of these).
    Complete,
    /// The first four notes, slowing down.
    Death,
    /// Something you bonked is far enough away to be a star.
    Twinkle,
    // ---- the recording session: every weapon, every button and every creature its own ----
    /// The Judge's stone gavel.
    Gavel,
    /// A blow that a shield took.
    Shield,
    /// Something small, on its way to space, telling everybody (`orbit.rs`).
    Wheee,
    // A weapon speaks when it fires (`audio::hear_weapons`): laser, rivets, kunai, antenna,
    // drones, lightning, a rocket and where it lands, cold air, the bouncing disc.
    Pew,
    Rivet,
    Thwip,
    Twang,
    Drone,
    Zap,
    Rocket,
    Boom,
    Frost,
    Ping,
    // The inside of the visor: something under the pointer, a card dealt, a card taken, no, a
    // number counting up, a stamp, a panel opening and closing.
    Hover,
    Deal,
    Pick,
    Deny,
    Tally,
    Stamp,
    Open,
    Close,
    /// Mission Control picks up the microphone, and puts it down.
    RadioOn,
    RadioOff,
    /// A small knock on the inside of a tank, a very long way away.
    Tank,
    // Milo, who has no words.
    Hup,
    Oof,
    Whoa,
    Laugh,
    Gasp,
    Sigh,
    Shiver,
    Yelp,
    // ---- the new neighbours (`neighbours::noise`) ----
    /// A nesting doll comes open.
    Nest,
    /// An answering machine: please speak after it.
    Beep,
    /// A satellite takes your measure.
    Sonar,
    /// A vacuum cleaner chokes on something, and lets go of it; and its bag, all at once.
    Choke,
    Bag,
    /// A finger on somebody's lips.
    Shush,
    /// A piñata is hit, and thinks it is funny.
    Sweets,
    Giggle,
    /// Something nice that is not a level: a power-up, an opened cage, a cursed elite's loot.
    Boon,
    /// The yo-yo finds a shin, and goes home along its string.
    Yoyo,
    // The sky does something (`events.rs`): a star on its way, and here; the light goes, and comes
    // back; every cap on the planet opens; somebody plays the tune on one finger; every cap on the
    // planet lets go.
    Starfall,
    Starhit,
    Umbra,
    Diamond,
    Unfold,
    OneFinger,
    LetGo,
    // ---- the bosses (P13, P20; `bosses/noise.rs`) ----
    /// The Party Line rings: two bells and a hammer between them.
    PhoneRing,
    /// Somebody takes the handset off its hook, and there is nobody there.
    PickUp,
    /// Eight metres of empty suit put a foot down, behind a wall.
    Tread,
    /// The beat before the ground lets go.
    Heart,
    /// One tooth of a very large music box (`SfxAt::pitch` says which).
    Comb,
    /// One helmet of the choir on its note.
    Aah,
    /// The air, torn.
    Rip,
    /// The last helmet. It cries, a little.
    Sob,
    // ---- the door (`door::bell`) ----
    /// Ding, dong: for whoever has rung, and for whoever is anywhere else on the planet.
    Doorbell,
    BellAfar,
    /// A thumb on the button.
    BellPush,
    /// The latch, and a hand's breadth of hinge; and it falls shut behind him.
    Ajar,
    DoorShut,
    // ---- BRRRR-9 (`sfx/rink.rs`) ----
    /// One stroke of a skate, and a hockey stop.
    Stride,
    SkateStop,
    /// The ring is closed; the ice goes; they come up on the other side; he falls in himself.
    RingShut,
    IceGoes,
    Fountain,
    Dunk,
    /// A plastic penguin takes hold.
    Hug,
    /// Somebody is ice, and then a hundred pieces.
    Freeze,
    Shatter,
    /// The northern lights come down; the light goes out of the snow; something opens, and looks.
    AuroraFalls,
    LightsOut,
    Opens,
    Turns,
    /// The buzzer, and the board that counts down to it.
    Horn,
    BoardTick,
    /// The Goalie gives one back, and catches one.
    Vend,
    Caught,
    /// The Snowman's head comes off, or goes on again.
    SnowHead,
}

#[derive(Message)]
pub struct SfxMsg(pub Sfx);

/// The same, from somewhere: it leans to the side it comes from, and fades on the way
/// (`foley::play_placed`). Commands can send one, so nobody needs a writer for it.
#[derive(Message, Clone, Copy, Debug)]
pub struct SfxAt {
    pub sfx: Sfx,
    pub pos: Vec3,
    /// Decibels and semitones on top of its row.
    pub db: f32,
    pub pitch: f32,
    /// The astronaut whose doing it is, if it is one's: a friend's is quieter than your own.
    pub by: Option<Entity>,
}

impl SfxAt {
    pub fn new(sfx: Sfx, pos: Vec3) -> Self {
        SfxAt { sfx, pos, db: 0.0, pitch: 0.0, by: None }
    }

    /// Something an astronaut did there.
    pub fn of(who: Entity, sfx: Sfx, pos: Vec3) -> Self {
        SfxAt { by: Some(who), ..SfxAt::new(sfx, pos) }
    }
}
