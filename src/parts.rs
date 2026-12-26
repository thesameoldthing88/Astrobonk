//! WHAT THE FIVE PARTS DO (`docs/ACT_THREE.md` §4). Whoever waits on a world leaves a piece of the mast
//! and a part of his suit, and from then on he wears it, whatever suit he is in. What they look like is
//! for `milo::gear`; that he has them, and in which state of repair, is `worn::Parts`.
//!
//! | part | what it does | as it came off | after three | from the Moon on |
//! |---|---|---|---|---|
//! | the FEELER | leans at the nearest thing he has not found | chests | and shrines | and postcards |
//! | the EPAULETTES | *Overruled*: one blow does nothing but *tock* | every 60 s | 45 s | 30 s |
//! | the OTHER GLOVE | brings in what lies about from further off | + 25 % | + 40 % | + 60 % |
//! | the BLADES | he slides half as far again, and cuts what he slides through | a nick | a cut | a slice |
//! | the LAMP | once a run it comes on when he goes down, and he gets up | with 40 % air | 60 % | 80 % |
//!
//! **Asked of the sheet, never of the save.** `PlayerState::worn` says the same on the host and on the
//! machine of the man himself, so whatever moves his own body (the slide) comes out alike on both of
//! them, and whatever the host alone decides (the blow, the lamp, the cut) it decides by what HE wears.
//! That a blow was overruled and that the lamp is out he is told with his health (`net::PlayerVitals`),
//! and so is everybody who looks at him.

use crate::config::HIT_IFRAMES;
use crate::content::journey::Part;
use crate::enemies::{Enemy, SpatialHash};
use crate::interact::{InteractKind, Pot};
use crate::messages::{HitBy, HitMsg};
use crate::net::{VITALS_LAMP_OUT, VITALS_OVERRULED};
use crate::planet::CurrentPlanet;
use crate::player::Player;
use crate::run::PlayerState;
use crate::sphere;
use crate::worn::{Shine, Worn};
use bevy::prelude::*;
use std::collections::HashMap;

pub mod noise;

/// Whatever a part comes to in each of its three states of repair; nothing, if he has not got it.
pub fn by<T: Copy>(worn: Worn, part: Part, each: [T; 3]) -> Option<T> {
    worn.parts.shine(part).map(|s| each[s as usize - 1])
}

// ------------------------------------------------------------------ in words

/// In the order he comes by them.
pub const ALL: [Part; 5] = [Part::Feeler, Part::Epaulettes, Part::OtherGlove, Part::Blades, Part::Lamp];

/// What it says on the label.
pub fn name(part: Part) -> &'static str {
    match part {
        Part::Feeler => "THE FEELER",
        Part::Epaulettes => "THE EPAULETTES",
        Part::OtherGlove => "THE OTHER GLOVE",
        Part::Blades => "THE BLADES",
        Part::Lamp => "THE LAMP",
    }
}

/// What it does for him, in this state of repair.
pub fn does(part: Part, s: Shine) -> String {
    let i = s as usize - 1;
    match part {
        Part::Feeler => match s {
            Shine::Scuffed => "It leans toward the nearest chest he has not opened.".into(),
            Shine::Clean => "It leans toward the nearest chest, or shrine, or whatever else he has not been to.".into(),
            Shine::Gold => "It leans toward whatever he has not found, postcards and all.".into(),
        },
        Part::Epaulettes => format!("Overruled: one blow does nothing at all. Ready again after {:.0} seconds.", OVERRULES_EVERY[i]),
        Part::OtherGlove => format!("What he picks up comes to him from {:.0}% further off.", (GRASPS[i] - 1.0) * 100.0),
        Part::Blades => format!("He slides half as far again, and cuts what he slides through ({:.0}).", CUTS[i]),
        Part::Lamp => format!("Once a run, when he goes down, it comes on, and he gets up again with {:.0}% of his air.", GETS_UP_WITH[i] * 100.0),
    }
}

/// The same on a strip of tape: what is new about it now.
pub fn news(part: Part, s: Shine) -> String {
    let i = s as usize - 1;
    let new = match (part, s) {
        (Part::Feeler, Shine::Scuffed) => "leans at chests".into(),
        (Part::Feeler, Shine::Clean) => "leans at shrines too".into(),
        (Part::Feeler, Shine::Gold) => "leans at everything".into(),
        (Part::Epaulettes, _) => format!("one blow in {:.0} s does nothing", OVERRULES_EVERY[i]),
        (Part::OtherGlove, _) => format!("reaches {:.0}% further", (GRASPS[i] - 1.0) * 100.0),
        (Part::Blades, Shine::Scuffed) => "slides on, and cuts".into(),
        (Part::Blades, _) => "cuts deeper".into(),
        (Part::Lamp, _) => format!("gets him up once, with {:.0}% air", GETS_UP_WITH[i] * 100.0),
    };
    format!("{}: {new}", name(part)).to_uppercase()
}

/// What Milo thinks: how it got like that, and what would make it better.
pub fn aside(s: Shine) -> &'static str {
    match s {
        Shine::Scuffed => "bent, but it works. after three times it will come up nicely.  M.",
        Shine::Clean => "as new. gold is for walking there from the Moon.  M.",
        Shine::Gold => "too good to wear. I wear it.  M.",
    }
}

/// What he has come by since he set out in what he had on.
pub fn brought(had: crate::worn::Parts, has: crate::worn::Parts) -> Vec<(Part, Shine)> {
    ALL.into_iter().filter_map(|p| Some((p, has.shine(p)?))).filter(|(p, s)| had.shine(*p).is_none_or(|was| was < *s)).collect()
}

// ------------------------------------------------------------------ the epaulettes

/// Seconds until they have something to say again.
pub const OVERRULES_EVERY: [f32; 3] = [60.0, 45.0, 30.0];
/// What is left of the moment he is safe for after any blow. (All of it, and his face would say ouch:
/// `milo::animate` reads the first third of it as pain.)
const LEFT_ALONE: f32 = HIT_IFRAMES * 0.7;

/// A blow is about to land on him. *Overruled*: it does not, and nothing that hangs on one does either.
pub fn overrules(ps: &mut PlayerState) -> bool {
    let Some(every) = by(ps.worn, Part::Epaulettes, OVERRULES_EVERY) else { return false };
    if ps.overruled > 0.0 {
        return false;
    }
    ps.overruled = every;
    ps.iframes = ps.iframes.max(LEFT_ALONE);
    true
}

// ------------------------------------------------------------------ the other glove

const GRASPS: [f32; 3] = [1.25, 1.40, 1.60];

/// How much further off a thing may lie and still come to him.
pub fn grasp(worn: Worn) -> f32 {
    by(worn, Part::OtherGlove, GRASPS).unwrap_or(1.0)
}

// ------------------------------------------------------------------ the blades

/// How much longer he keeps his way on his back: the kick lasts so much longer, and what comes after
/// it dies away so much more slowly.
pub fn glide(worn: Worn) -> f32 {
    if worn.parts.shine(Part::Blades).is_some() {
        1.5
    } else {
        1.0
    }
}

/// What a cut does before his own hand is in it. (A Slam at full tilt is ninety, over a crater; this is
/// a thin line, but it is as long as he can keep it going.)
const CUTS: [f32; 3] = [12.0, 20.0, 32.0];
/// How far to either side of him the edges are.
const EDGE: f32 = 0.95;

/// HOST: whatever he slides through is cut, each of them once a slide.
pub fn cut(
    hash: Res<SpatialHash>,
    planet: Res<CurrentPlanet>,
    bodies: Query<(Entity, &Player, &PlayerState, &Transform)>,
    crowd: Query<&Enemy, Without<Pot>>,
    mut hits: MessageWriter<HitMsg>,
    mut slides: Local<HashMap<Entity, (f32, Vec<Entity>)>>,
) {
    slides.retain(|e, _| bodies.contains(*e));
    let mut rng = rand::thread_rng();
    for (e, p, ps, tf) in &bodies {
        let Some(edge) = by(ps.worn, Part::Blades, CUTS) else { continue };
        let (since, met) = slides.entry(e).or_default();
        // (a slide that is younger than the last one was is another)
        if p.slide_timer <= 0.0 || p.slide_age < *since {
            met.clear();
        }
        *since = if p.slide_timer > 0.0 { p.slide_age } else { 0.0 };
        if p.slide_timer <= 0.0 || !p.grounded || ps.dead {
            continue;
        }
        for (te, _) in hash.near(tf.translation, EDGE + 1.5) {
            let Ok(en) = crowd.get(te) else { continue };
            if met.contains(&te) || sphere::arc_dist(en.dir, p.dir, planet.radius) > EDGE + en.scale * 0.5 {
                continue;
            }
            met.push(te);
            let (cm, crit) = crate::combat::roll_crit(ps.crit_chance(), ps.crit_damage(), &mut rng);
            let elite = if en.elite { ps.stats.elite_damage } else { 1.0 };
            hits.write(HitMsg { source: Some(e), target: te, amount: edge * ps.damage_mult() * cm * elite, crit, knock: Vec3::ZERO, by: HitBy::Other });
        }
    }
}

// ------------------------------------------------------------------ the lamp

/// How much of his air he gets up with. (`items::resolve_death_save` has the line.)
pub const GETS_UP_WITH: [f32; 3] = [0.40, 0.60, 0.80];

/// What he would get up with now, if he went down: once a run.
pub fn lamp(ps: &PlayerState) -> Option<f32> {
    if ps.lamp_used {
        return None;
    }
    by(ps.worn, Part::Lamp, GETS_UP_WITH)
}

// ------------------------------------------------------------------ the feeler

/// Nearer than this it cannot keep still any more, metres.
pub const QUIVERS: f32 = 11.0;

/// Whether a feeler in this state of repair cares for a thing. (Postcards: whoever puts them into the
/// worlds adds them to the last line.)
pub fn smells(shine: Shine, kind: InteractKind) -> bool {
    use InteractKind::*;
    match kind {
        Chest | RewardChest | Hoard | Cage => true,
        GreedShrine | MagnetShrine | Moai | Microwave | ShadyGuy => shine >= Shine::Clean,
        _ => false,
    }
}

/// Which way along the ground the nearest of all these is from `here`, and how many metres off.
pub fn scent(shine: Shine, here: Vec3, radius: f32, things: impl Iterator<Item = (InteractKind, Vec3)>) -> Option<(Vec3, f32)> {
    let (at, far) = things
        .filter(|(kind, _)| smells(shine, *kind))
        .map(|(_, dir)| (dir, sphere::arc_dist(here, dir, radius)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(((at - here * at.dot(here)).try_normalize()?, far))
}

// ------------------------------------------------------------------ on the wire

/// What of this everybody who looks at him is told, in the bits of `net::PlayerVitals::status`.
pub fn status(ps: &PlayerState) -> u8 {
    (if ps.overruled > 0.0 { VITALS_OVERRULED } else { 0 }) | (if ps.lamp_used { VITALS_LAMP_OUT } else { 0 })
}

/// JOINER: my own sheet, as the host's copy of me has it.
pub fn adopt(ps: &mut PlayerState, status: u8) {
    if status & VITALS_OVERRULED == 0 {
        ps.overruled = 0.0;
    } else if ps.overruled <= 0.0 {
        ps.overruled = by(ps.worn, Part::Epaulettes, OVERRULES_EVERY).unwrap_or(0.0);
    }
    // (once a run: what is spent stays spent)
    ps.lamp_used |= status & VITALS_LAMP_OUT != 0;
}

/// Headless self-check: every part does what it says in each state of repair and nothing at all when he
/// has not got it, and what a joiner is told is what the host has.
pub fn self_check(save: &crate::save::MetaSave) -> Result<(), String> {
    use crate::content::characters::SuitKind;
    let all = [Shine::Scuffed, Shine::Clean, Shine::Gold];
    let wearing = |part: Part, s: Shine| {
        let mut ps = PlayerState::new(SuitKind::Buzz, save);
        ps.worn = Worn { parts: crate::worn::Parts::default().with(part, s), ..Worn::default() };
        ps
    };
    let mut bare = PlayerState::new(SuitKind::Buzz, save);
    bare.worn = Worn::default();
    if overrules(&mut bare) || grasp(bare.worn) != 1.0 || glide(bare.worn) != 1.0 || lamp(&bare).is_some() || bare.overruled != 0.0 {
        return Err("parts: somebody who has none of them is helped by one".into());
    }
    let (mut every, mut far, mut air) = (f32::INFINITY, bare.pickup_range(), 0.0);
    for s in all {
        let mut ps = wearing(Part::Epaulettes, s);
        if !overrules(&mut ps) || overrules(&mut ps) || ps.overruled >= every || ps.iframes <= 0.0 {
            return Err(format!("parts: the epaulettes ({s:?}) overrule every blow, or none, or no sooner than worse ones"));
        }
        every = ps.overruled;
        if status(&ps) & VITALS_OVERRULED == 0 {
            return Err("parts: nobody is told that a blow was overruled".into());
        }
        // ...and on the other machine: spent at once, and ready when the host says so
        let mut his = wearing(Part::Epaulettes, s);
        adopt(&mut his, status(&ps));
        let spent = his.overruled > 0.0;
        adopt(&mut his, 0);
        if !spent || his.overruled > 0.0 {
            return Err("parts: a joiner's epaulettes are not what the host's copy of them is".into());
        }
        let ps = wearing(Part::OtherGlove, s);
        if ps.pickup_range() <= far {
            return Err(format!("parts: the other glove ({s:?}) reaches no further"));
        }
        far = ps.pickup_range();
        let mut ps = wearing(Part::Lamp, s);
        let gets = lamp(&ps).unwrap_or(0.0);
        ps.lamp_used = true;
        if gets <= air || lamp(&ps).is_some() || status(&ps) & VITALS_LAMP_OUT == 0 {
            return Err(format!("parts: the lamp ({s:?}) comes on never, or for ever, or for no more air than a worse one"));
        }
        air = gets;
        if glide(wearing(Part::Blades, s).worn) != 1.5 {
            return Err("parts: the blades do not glide".into());
        }
    }
    // what he comes home with is what he did not set out in, or not like that
    let had = crate::worn::Parts::default().with(Part::Feeler, Shine::Clean).with(Part::Lamp, Shine::Scuffed);
    let has = had.with(Part::Lamp, Shine::Gold).with(Part::Blades, Shine::Scuffed);
    if brought(had, has) != [(Part::Blades, Shine::Scuffed), (Part::Lamp, Shine::Gold)] || !brought(has, has).is_empty() {
        return Err(format!("parts: he comes home with {:?}", brought(had, has)));
    }
    // whatever he has brought back, and in whatever state of repair: the wire carries it, and a save
    // that is written with it is read with it
    for n in 0..4u32.pow(ALL.len() as u32) {
        let mut mine = crate::save::MetaSave::default();
        let mut want = crate::worn::Parts::default();
        for (i, (world, fight)) in crate::content::journey::fights().enumerate() {
            let Some(s) = (n >> (2 * i) & 3).checked_sub(1).map(|k| all[k as usize]) else { continue };
            mine.counters.beaten.insert(world, if s == Shine::Scuffed { 1 } else { crate::worn::CLEAN });
            if s == Shine::Gold {
                mine.counters.golden.insert(world);
            }
            want = want.with(fight.part, s);
        }
        let worn = Worn { parts: want, ..Worn::default() };
        if Worn::from_wire(worn.to_wire()) != worn {
            return Err(format!("parts: {want:?} is something else on the other machine"));
        }
        if n % 31 == 0 {
            let read = serde_json::to_string(&mine).and_then(|s| serde_json::from_str::<crate::save::MetaSave>(&s));
            if !read.as_ref().is_ok_and(|back| Worn::of(back, SuitKind::Buzz) == worn) {
                return Err(format!("parts: a save with {want:?} in it does not come back: {:?}", read.err()));
            }
        }
    }
    // it leans at the nearest thing it cares for, along the ground, whatever else is nearer
    let here = Vec3::Y;
    let at = |deg: f32| Quat::from_rotation_z(-deg.to_radians()) * here;
    let things = [(InteractKind::Bell, at(2.0)), (InteractKind::Moai, at(-12.0)), (InteractKind::Chest, at(30.0))];
    for (s, want) in [(Shine::Scuffed, Vec3::X), (Shine::Clean, Vec3::NEG_X)] {
        let Some((way, far)) = scent(s, here, 20.0, things.into_iter()) else { return Err("parts: the feeler finds nothing".into()) };
        if way.distance(want) > 1e-3 || far <= 0.0 {
            return Err(format!("parts: the feeler ({s:?}) leans {way:?} and not {want:?}"));
        }
    }
    if scent(Shine::Gold, here, 20.0, std::iter::empty()).is_some() {
        return Err("parts: the feeler leans at nothing".into());
    }
    Ok(())
}
