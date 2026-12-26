//! WHAT IS GOING ON WITH HIM: a row of small patches over his oxygen, each with a word or a
//! number. Power-ups run down like a clock hand; an item or a tome with a condition shows up
//! while the condition holds, with what it is worth right now, so "+12% from the descent" is
//! something you can read. What is only waiting says nothing (a spent Dead Man's Tether goes
//! dark in the tray). Then the three readouts that earn a place of their own: the COMET
//! he is dragging, the ANTIPODE he could blink to, and the ASSISTS he is flying with.

use super::hud::{MidHud, RIM};
use super::kit::{column, hex, legible, row, Feel, Kit, Motion, Nest, Sticker, Sweep, Tape, CREAM, GOLD, MINT, SKY};
use super::patches::{Patch, Sign};
use crate::config::*;
use crate::content::items::ItemKind;
use crate::content::tomes::TomeKind;
use crate::content::weapons::{Behavior, WeaponKind};
use crate::input::Act;
use crate::player::LocalPlayer;
use crate::run::{PlayerState, PowerupKind, RunState};
use crate::save::MetaSave;
use bevy::prelude::*;

/// More than anyone has managed to have going on at once.
const POOL: usize = 16;
const PATCH: f32 = 36.0;
/// How often the numbers on them are read again: fast enough to watch, slow enough to read,
/// and a tenth of the layouts.
const READ_EVERY: f32 = 0.12;

#[derive(Component)]
pub struct Chip(usize);
#[derive(Component)]
pub struct ChipPatch(usize);
#[derive(Component)]
pub struct ChipSweep(usize);
#[derive(Component)]
pub struct ChipWords(usize);

#[derive(Component)]
pub struct CometBox;
#[derive(Component)]
pub struct CometCount;
#[derive(Component)]
pub struct CometTube;
#[derive(Component)]
pub struct CometPatch;

#[derive(Component)]
pub struct Dial;
#[derive(Component)]
pub struct DialHoop;
#[derive(Component)]
pub struct DialCount;
#[derive(Component)]
pub struct DialBand;
#[derive(Component)]
pub struct DialKey;
#[derive(Component)]
pub struct DialWords;

#[derive(Component)]
pub struct AssistBox;

pub fn spawn(root: &mut Nest, kit: &Kit) {
    // over the oxygen, growing upwards
    root.spawn((MidHud, Node { position_type: PositionType::Absolute, left: Val::Px(RIM + 118.0), bottom: Val::Px(95.0), width: Val::Px(390.0), flex_wrap: FlexWrap::WrapReverse, align_items: AlignItems::FlexEnd, row_gap: Val::Px(4.0), ..row(8.0) })).with_children(|p| {
        for i in 0..POOL {
            p.spawn((Chip(i), Node { min_width: Val::Px(PATCH), align_items: AlignItems::Center, display: Display::None, flex_shrink: 0.0, ..column(-9.0) }, Motion::default())).with_children(|p| {
                p.spawn(Node { width: Val::Px(PATCH), height: Val::Px(PATCH), ..default() }).with_children(|p| {
                    p.spawn((ChipPatch(i), kit.patch(Patch::Sign(Sign::Hoop), PATCH)));
                    let inset = Val::Px(PATCH * 0.115);
                    p.spawn((ChipSweep(i), Sweep::shadow(), Node { position_type: PositionType::Absolute, left: inset, top: inset, right: inset, bottom: inset, border_radius: BorderRadius::MAX, ..default() }));
                });
                p.spawn((ChipWords(i), Sticker::new("", 14.0, CREAM)));
            });
        }
    });

    // the comet he is dragging: high on the right, out of the way and hard to miss
    root.spawn((MidHud, Node { position_type: PositionType::Absolute, right: Val::Px(RIM), top: Val::Percent(33.0), ..default() })).with_children(|p| {
        p.spawn((CometBox, Node { align_items: AlignItems::FlexEnd, ..column(2.0) }, Motion::from(Vec2::new(60.0, 0.0), 0.0), Visibility::Hidden)).with_children(|p| {
            p.spawn(row(4.0)).with_children(|p| {
                p.spawn((CometCount, Sticker::new("", 30.0, CREAM), Motion::default()));
                p.spawn((CometPatch, kit.patch(Patch::Sign(Sign::Comet), 56.0), Motion::default()));
            });
            kit.meter(p, Node { width: Val::Px(150.0), ..default() }, 14.0, GOLD, 0.0).insert(CometTube);
        });
    });

    // the far side of the planet, over his head
    root.spawn((MidHud, Node { position_type: PositionType::Absolute, left: Val::Px(RIM), bottom: Val::Px(134.0), ..default() })).with_children(|p| {
        p.spawn((Dial, Node { align_items: AlignItems::Center, ..column(2.0) }, Visibility::Hidden)).with_children(|p| {
            kit.tape(p, Tape::Ink, "FAR SIDE", 13.0, -0.03);
            p.spawn(Node { width: Val::Px(62.0), height: Val::Px(62.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
                let inset = Val::Px(6.0);
                p.spawn((Node { position_type: PositionType::Absolute, left: inset, top: inset, right: inset, bottom: inset, border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(hex(0x2C2C5C))));
                let (n, img) = kit.patch(Patch::Sign(Sign::Hoop), 62.0);
                p.spawn((DialHoop, Node { position_type: PositionType::Absolute, ..n }, img, Motion::default()));
                p.spawn((DialCount, Sticker::new("0", 22.0, CREAM)));
            });
            p.spawn((DialBand, Sticker::new("", 14.0, CREAM)));
            p.spawn((DialKey, row(5.0))).with_children(|p| {
                kit.key(p, Act::Blink, 14.0);
                p.spawn((DialWords, Sticker::new("", 14.0, CREAM)));
            });
        });
    });
}

/// Under the tally: what the rules have been eased by, so nobody mistakes an eased run for a
/// canon one.
pub fn spawn_assist(p: &mut Nest) {
    p.spawn((AssistBox, Node { align_items: AlignItems::FlexEnd, margin: UiRect::top(Val::Px(6.0)), ..column(4.0) }));
}

/// One of them.
struct Going {
    patch: Patch,
    words: String,
    /// How much of its time is still to run, for what runs down.
    left: Option<f32>,
    mood: Mood,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    Good,
    Plain,
    /// Against him.
    Bad,
    /// Carried, but it has nothing to say at the moment.
    Spent,
}

fn pct(v: f32) -> String {
    format!("+{:.0}%", v * 100.0)
}

/// Everything there is to say about him just now, in an order that does not jump about.
#[allow(clippy::too_many_arguments)]
fn read(ps: &PlayerState, run: &RunState, sky: Option<&crate::events::On>, farside: bool, procs: &crate::items::ItemProcs, wprocs: &crate::arsenal::WeaponProcs, full: &mut Vec<(PowerupKind, f32)>) -> Vec<Going> {
    let mut out: Vec<Going> = Vec::new();
    let mut add = |patch: Patch, words: String, mood: Mood| out.push(Going { patch, words, left: None, mood });
    // what is wrong comes first
    if procs.jam > 0.0 {
        add(Patch::Sign(Sign::Static), "JAMMED".into(), Mood::Bad);
    }
    if ps.thorned > 0.0 {
        add(Patch::Stat(crate::stats::StatKind::Thorns), "SNAGGED".into(), Mood::Bad);
    }
    // what he found
    full.retain(|(k, _)| ps.powerups.iter().any(|(p, _)| p == k));
    for (k, secs) in &ps.powerups {
        match full.iter_mut().find(|(p, _)| p == k) {
            Some((_, whole)) => *whole = whole.max(*secs),
            None => full.push((*k, secs.max(0.1))),
        }
    }
    for (k, secs) in &ps.powerups {
        let whole = full.iter().find(|(p, _)| p == k).map_or(1.0, |f| f.1);
        out.push(Going { patch: Patch::Power(*k), words: format!("{:.0}s", secs.ceil()), left: Some(1.0 - secs / whole), mood: Mood::Good });
    }
    // what the sky is doing, and how long it means to. (Whoever walks by in the snow is not timed.)
    if let Some(on) = sky.filter(|on| on.kind != crate::events::EventKind::Whiteout) {
        out.push(Going { patch: Patch::Sign(Sign::Sky(on.kind)), words: format!("{:.0}s", on.left().ceil()), left: Some(on.age / on.secs()), mood: Mood::Plain });
    }
    let mut add = |patch: Patch, words: String, mood: Mood| out.push(Going { patch, words, left: None, mood });
    // the ground's own rules, where he is standing
    if ps.night_bonus() > 0.0 {
        add(Patch::Tome(TomeKind::Nightfall), pct(ps.night_bonus()), Mood::Good);
    } else if ps.night {
        add(Patch::Tome(TomeKind::Nightfall), "NIGHT".into(), Mood::Plain);
    }
    if farside {
        add(Patch::Tome(TomeKind::Horizon), "FARSIDE".into(), Mood::Plain);
    }
    if run.sun_shrink > 0.0 {
        add(Patch::Item(ItemKind::DevouredSunShard), format!("SUN -{:.0}%", run.sun_shrink * 100.0), Mood::Plain);
    }
    // what he is carrying, while it is doing something
    if ps.has_item(ItemKind::AntiGravBoots) && ps.airborne {
        add(Patch::Item(ItemKind::AntiGravBoots), format!("{:.1}s", procs.hover_left.max(0.0)), Mood::Good);
    }
    if ps.has_item(ItemKind::IcarusBoots) && ps.airborne {
        add(Patch::Item(ItemKind::IcarusBoots), "UP".into(), Mood::Good);
    }
    let dirs = ps.encircle_dirs.count_ones();
    if dirs > 0 {
        add(Patch::Item(ItemKind::EncirclementBonus), pct(ENCIRCLE_DMG_PER_DIR * dirs as f32 * ps.item_power(ItemKind::EncirclementBonus)), Mood::Good);
    }
    let downhill = DOWNHILL_DMG_PER_M * ps.descent_m * ps.item_power(ItemKind::DownhillMomentum);
    if downhill >= 0.01 {
        add(Patch::Item(ItemKind::DownhillMomentum), pct(downhill), Mood::Good);
    }
    if ps.widow_active() {
        add(Patch::Item(ItemKind::WidowsRing), pct(WIDOW_STAT_BONUS), Mood::Good);
    } else if ps.has_item(ItemKind::WidowsRing) && procs.widow_cd > 0.0 {
        add(Patch::Item(ItemKind::WidowsRing), format!("{:.0}s", procs.widow_cd), Mood::Spent);
    }
    if ps.crowd_bonus() >= 0.005 {
        add(Patch::Tome(TomeKind::Encirclement), pct(ps.crowd_bonus()), Mood::Good);
    }
    if ps.momentum_bonus() >= 0.005 {
        add(Patch::Tome(TomeKind::Momentum), pct(ps.momentum_bonus()), Mood::Good);
    }
    // the weapons that run on a condition: the Yo-Yo's un-hit combo, FULL DISCHARGE's charge
    if let Some(w) = ps.weapons.iter().find(|w| matches!(w.kind.def().behavior, Behavior::Tether { .. })) {
        let words = if wprocs.payout > 0.95 { "GARROTE!".to_string() } else { format!("x{:.0} {}", wprocs.combo.floor(), pct(crate::arsenal::combo_mult(wprocs.combo) - 1.0)) };
        add(Patch::Weapon(w.kind), words, Mood::Good);
    }
    if ps.weapons.iter().any(|w| w.kind == WeaponKind::FullDischarge) {
        let k = (wprocs.discharge / FULL_DISCHARGE_SECS).min(1.0);
        out.push(Going { patch: Patch::Weapon(WeaponKind::FullDischarge), words: format!("{:.0}%", k * 100.0), left: Some(1.0 - k), mood: if k >= 1.0 { Mood::Good } else { Mood::Plain } });
    }
    out.truncate(POOL);
    out
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_chips(
    time: Res<Time<Real>>,
    (run, planet, save, kit, event): (Res<RunState>, Res<crate::planet::CurrentPlanet>, Res<MetaSave>, Res<Kit>, Res<crate::events::Event>),
    q_ps: Query<(&PlayerState, &crate::items::ItemProcs, &crate::arsenal::WeaponProcs, &crate::player::Player), With<LocalPlayer>>,
    mut nodes: Query<(Ref<Chip>, &mut Node, &mut Motion)>,
    mut faces: Query<(&ChipPatch, &mut ImageNode)>,
    mut sweeps: Query<(&ChipSweep, &mut Sweep)>,
    mut words: Query<(&ChipWords, &mut Sticker)>,
    mut next: Local<f32>,
    mut full: Local<Vec<(PowerupKind, f32)>>,
    mut showing: Local<Vec<(Patch, Mood)>>,
) {
    *next -= time.delta_secs();
    // a fresh HUD has empty chips whatever the last one showed
    let fresh = nodes.iter().next().is_some_and(|(c, ..)| c.is_added());
    if fresh {
        showing.clear();
    } else if *next > 0.0 {
        return;
    }
    *next = READ_EVERY;
    let Ok((ps, procs, wprocs, body)) = q_ps.single() else { return };
    let farside = crate::daynight::is_farside(crate::daynight::has_farside(planet.kind), body.dir);
    let signs = read(ps, &run, event.now(), farside, procs, wprocs, &mut full);
    let danger = save.accessibility.palette.danger();
    for (chip, mut node, mut motion) in &mut nodes {
        let on = chip.0 < signs.len();
        let d = if on { Display::Flex } else { Display::None };
        if node.display != d {
            node.display = d;
        }
        if on && showing.get(chip.0).map(|s| s.0) != Some(signs[chip.0].patch) {
            motion.bypass_change_detection().punch(1.0);
        }
    }
    for (c, mut img) in &mut faces {
        let Some(s) = signs.get(c.0) else { continue };
        if showing.get(c.0) != Some(&(s.patch, s.mood)) {
            *img = kit.patch_image(s.patch);
            img.color = if s.mood == Mood::Spent { Color::srgb(0.55, 0.55, 0.62) } else { Color::WHITE };
        }
    }
    for (c, mut w) in &mut sweeps {
        let left = signs.get(c.0).and_then(|s| s.left).unwrap_or(0.0);
        if w.left != left {
            w.left = left;
        }
    }
    for (c, mut w) in &mut words {
        let Some(s) = signs.get(c.0) else { continue };
        Sticker::say(&mut w, &s.words);
        Sticker::paint(&mut w, match s.mood {
            Mood::Good => MINT.mix(&CREAM, 0.35),
            Mood::Plain => CREAM,
            Mood::Bad => legible(danger.mix(&CREAM, 0.3), 5.0),
            Mood::Spent => hex(0xB9B9CC),
        });
    }
    *showing = signs.iter().map(|s| (s.patch, s.mood)).collect();
}

// ------------------------------------------------------------------ the comet

/// The tail he is dragging and how near it is to going off. It gets hotter as it fills.
#[allow(clippy::type_complexity)]
pub fn update_comet_hud(
    comet: Res<crate::comet::Comet>,
    feel: Res<Feel>,
    mut b: Query<(&mut Visibility, &mut Motion), With<CometBox>>,
    mut count: Query<(&mut Sticker, &mut Motion), (With<CometCount>, Without<CometBox>)>,
    mut patch: Query<&mut Motion, (With<CometPatch>, Without<CometBox>, Without<CometCount>)>,
    mut tube: Query<&mut super::kit::Meter, With<CometTube>>,
) {
    let Ok((mut vis, mut arrive)) = b.single_mut() else { return };
    let on = comet.active || comet.flash > 0.0;
    if vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden }) && on {
        arrive.replay();
    }
    if !on {
        return;
    }
    let went_off = comet.flash > 0.0;
    if let Ok((mut s, mut m)) = count.single_mut() {
        let words = if went_off { "COMET!".to_string() } else { format!("x{}", comet.count) };
        let more = s.text != words;
        if Sticker::say(&mut s, words) && more {
            m.punch(if went_off { 1.3 } else { 0.3 });
        }
        // eight steps from amber to white hot
        let heat = (comet.progress * 8.0).round() / 8.0;
        Sticker::paint(&mut s, if went_off { CREAM } else { GOLD.mix(&Color::WHITE, 0.65 * heat) });
    }
    if let Ok(mut m) = patch.single_mut() {
        let m = m.bypass_change_detection();
        m.shiver = if feel.shake > 0.0 { 3.0 * comet.progress * comet.progress } else { 0.0 };
        m.size = 1.0 + 0.18 * comet.progress;
    }
    if let Ok(mut t) = tube.single_mut() {
        let to = if went_off { 1.0 } else { comet.progress };
        if (t.to - to).abs() > 0.004 {
            t.to = to;
        }
    }
}

// ------------------------------------------------------------------ the far side

/// The antipode dial (§4 "the off-screen threat ring shows antipode density"): the count the
/// host takes at the local astronaut's far pole every quarter second, named in a band word
/// (shape + text + colour, §13: never colour alone), The Static or a boss called out, and the
/// blink's charge. It reads only the local body's `NetItemVis`, written by the host for its
/// own body and adopted by a joiner from the host's copy of it, so both HUDs are one path.
/// The ring throbs, slowly and never a flash, while the far side is a wall.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_antipode_dial(
    save: Res<MetaSave>,
    q_ps: Query<(&PlayerState, &crate::net::NetItemVis), With<LocalPlayer>>,
    mut dial: Query<&mut Visibility, With<Dial>>,
    mut hoop: Query<(&mut ImageNode, &mut Motion), With<DialHoop>>,
    mut words: ParamSet<(Query<&mut Sticker, With<DialCount>>, Query<&mut Sticker, With<DialBand>>, Query<&mut Sticker, With<DialWords>>)>,
    mut key: Query<(&mut Node, &Children), With<DialKey>>,
    mut nodes: Query<&mut Node, Without<DialKey>>,
) {
    use crate::net::{ITEMVIS_ANTIPODE_BOSS, ITEMVIS_ANTIPODE_STATIC, ITEMVIS_INSURED};
    use crate::techs::AntipodeBand;
    let Ok(mut vis) = dial.single_mut() else { return };
    let Ok((ps, net)) = q_ps.single() else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    let blink = ps.has_item(ItemKind::AntipodeBlink);
    let insured = ps.has_item(ItemKind::BoomerangInsurance);
    let on = blink || insured;
    vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if !on {
        return;
    }
    let danger = legible(save.accessibility.palette.danger(), 3.0);
    let count = net.antipode as u32;
    let band = AntipodeBand::of(count);
    let (label, color) = if net.flags & ITEMVIS_ANTIPODE_STATIC != 0 {
        ("THE STATIC", danger)
    } else if net.flags & ITEMVIS_ANTIPODE_BOSS != 0 {
        ("BOSS", danger)
    } else {
        match band {
            AntipodeBand::Clear => (band.label(), MINT),
            AntipodeBand::Thin => (band.label(), SKY),
            AntipodeBand::Crowded => (band.label(), GOLD),
            AntipodeBand::Wall => (band.label(), danger),
        }
    };
    let alarm = band == AntipodeBand::Wall || net.flags & (ITEMVIS_ANTIPODE_STATIC | ITEMVIS_ANTIPODE_BOSS) != 0;
    if let Ok((mut img, mut m)) = hoop.single_mut() {
        if img.color != color {
            img.color = color;
        }
        m.bypass_change_detection().throb = if alarm { (0.08, 1.2) } else { (0.0, 0.0) };
    }
    if let Ok(mut s) = words.p0().single_mut() {
        Sticker::say(&mut s, if count >= 255 { "255+".to_string() } else { count.to_string() });
    }
    if let Ok(mut s) = words.p1().single_mut() {
        Sticker::say(&mut s, label);
        Sticker::paint(&mut s, legible(color.mix(&CREAM, 0.35), 5.0));
    }
    let charged = net.blink_cd == 0;
    let policy = match (insured, net.flags & ITEMVIS_INSURED != 0) {
        (false, _) => "",
        (true, true) => "INSURED",
        (true, false) => "POLICY PAID",
    };
    let words_now = match (blink, charged) {
        (true, true) => "BLINK".to_string(),
        (true, false) => format!("BLINK {}s", net.blink_cd),
        (false, false) => format!("RECHARGE {}s", net.blink_cd),
        (false, true) => policy.to_string(),
    };
    if let Ok(mut s) = words.p2().single_mut() {
        Sticker::say(&mut s, &words_now);
        Sticker::paint(&mut s, if charged { CREAM } else { hex(0xB9B9CC) });
    }
    // the key is only there when pressing it does something
    if let Ok((_, kids)) = key.single_mut() {
        if let Some(mut n) = kids.first().and_then(|k| nodes.get_mut(*k).ok()) {
            let d = if blink && charged { Display::Flex } else { Display::None };
            if n.display != d {
                n.display = d;
            }
        }
    }
}

// ------------------------------------------------------------------ the assists

/// The assists in force, so nobody mistakes an eased run for a canon one, a joiner included
/// (whose run is the host's: `RunState::assist` arrives in RunSnapMsg), and the "one more
/// chance" token while it is still in hand.
pub fn update_assist_hud(mut commands: Commands, kit: Res<Kit>, run: Res<RunState>, q_ps: Query<&PlayerState, With<LocalPlayer>>, q: Query<Entity, With<AssistBox>>, mut shown: Local<Option<(Entity, bool, Option<bool>)>>) {
    let Ok(at) = q.single() else { return };
    let token = match q_ps.single() {
        Ok(ps) if run.assist.revive_token => Some(ps.revive_token_ready(&run.assist)),
        _ => None,
    };
    let now = (at, run.assisted, token);
    if *shown == Some(now) {
        return;
    }
    *shown = Some(now);
    commands.entity(at).despawn_related::<Children>();
    if !run.assisted {
        return;
    }
    commands.entity(at).with_children(|p| {
        kit.tape(p, Tape::Cream, "ASSISTED", 13.0, 0.02);
        if let Some(ready) = token {
            let (tape, words) = if ready { (Tape::Mint, "ONE MORE CHANCE") } else { (Tape::Ink, "CHANCE USED") };
            kit.tape(p, tape, words, 13.0, -0.015);
        }
    });
}
