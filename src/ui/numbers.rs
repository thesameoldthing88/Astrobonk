//! DAMAGE NUMBERS: a fixed pool of small stickers, thrown up where the hit landed. Each pops,
//! settles, drifts up and is gone; a crit is bigger, crooked, and has a burst behind it.
//! Nearby rapid hits MERGE into a running sum, which jumps each time it grows, so swarm fights
//! stay readable instead of becoming number confetti. In a crowd that goes for whatever would
//! touch **on the glass**: two numbers on top of each other are no numbers at all. How much
//! merges, which numbers show at all and how big they are is the player's call (§13: Full /
//! Merged-only / Crits-only / Off + size).
//!
//! They move by `UiTransform` alone: sixty-four nodes with a new place every frame would
//! otherwise be sixty-four reasons to lay the whole screen out again.

use super::kit::{ease_out, overshoot, Feel, Kit, Sticker, CREAM, GOLD, MINT, PINK, SKY, VIOLET};
use crate::config::*;
use crate::messages::{NumKind, NumberMsg};
use crate::player::PlayerRig;
use crate::save::{MetaSave, NumberMode};
use bevy::prelude::*;

const NUM_LIFE: f32 = 0.8;
/// Two sizes of type, and everything between them is scale: every other size would be another
/// atlas of glyphs.
const SMALL: f32 = 22.0;
const LARGE: f32 = 30.0;
/// The size `Sticker`'s burst is drawn at before it is scaled to the number.
const BURST: f32 = 74.0;

#[derive(Component)]
pub struct DamageNumber {
    pub active: bool,
    pub world: Vec3,
    pub life: f32,
    pub max_life: f32,
    pub value: f32,
    /// How much of that was struck by crits. (One of them in a sum of twenty blows does not make
    /// it one, or every number over a horde would be gold with a burst behind it.)
    struck: f32,
    pub crit: bool,
    pub kind: NumKind,
    /// Since it was thrown, and since it last grew.
    age: f32,
    grew: f32,
    /// How big it is at rest, and how crooked.
    size: f32,
    lean: f32,
    /// How many letters, which is how wide the burst has to be.
    wide: f32,
    /// Where it hangs on the glass, and half of what it takes up there. UI units.
    at: Vec2,
    room: Vec2,
    words: Entity,
    burst: Entity,
}

#[derive(Resource, Default)]
pub struct NumberCursor(pub usize);

pub fn spawn_number_pool(mut commands: Commands, kit: Res<Kit>) {
    let hidden = || (UiTransform::from_scale(Vec2::ZERO), Visibility::Hidden, Pickable::IGNORE);
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            // the world's, not the HUD's: anything on the glass is in front of it
            GlobalZIndex(-1),
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            // a point, with whatever it holds centred on it
            let point = || Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Px(0.0), height: Val::Px(0.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
            for _ in 0..DAMAGE_NUMBER_POOL {
                let (mut words, mut burst) = (Entity::PLACEHOLDER, Entity::PLACEHOLDER);
                let mut e = root.spawn((point(), hidden()));
                e.with_children(|p| {
                    let square = Node { position_type: PositionType::Absolute, width: Val::Px(BURST), height: Val::Px(BURST), left: Val::Px(-BURST * 0.5), top: Val::Px(-BURST * 0.5), ..default() };
                    burst = p.spawn((square, kit.picture(&kit.burst, PINK), UiTransform::default(), Visibility::Hidden, Pickable::IGNORE)).id();
                    words = p.spawn((Sticker::new("", SMALL, CREAM), Node { flex_shrink: 0.0, ..default() }, Pickable::IGNORE)).id();
                });
                e.insert(DamageNumber {
                    active: false,
                    world: Vec3::ZERO,
                    life: 0.0,
                    max_life: NUM_LIFE,
                    value: 0.0,
                    struck: 0.0,
                    crit: false,
                    kind: NumKind::Hit,
                    age: 0.0,
                    grew: 0.0,
                    size: 1.0,
                    lean: 0.0,
                    wide: 1.0,
                    at: NOWHERE,
                    room: Vec2::ZERO,
                    words,
                    burst,
                });
            }
        });
    commands.init_resource::<NumberCursor>();
}

/// Off the glass.
const NOWHERE: Vec2 = Vec2::splat(f32::MIN);

/// Half of what so many letters take up, at so many units of type.
fn half(letters: f32, type_size: f32) -> Vec2 {
    Vec2::new(letters * 0.31, 0.46) * type_size
}

/// Over ten thousand nobody reads the last figures, and eight of them in a row are a wall.
fn figures(v: f32) -> String {
    match v {
        v if v < 9_999.5 => format!("{v:.0}"),
        v if v < 99_950.0 => format!("{:.1}K", v / 1e3),
        v if v < 999_500.0 => format!("{:.0}K", v / 1e3),
        v if v < 9_950_000.0 => format!("{:.1}M", v / 1e6),
        v => format!("{:.0}M", v / 1e6),
    }
}

/// Where a number belongs on the glass, `rise` metres above where it was thrown up. None if that
/// is behind him, or round the back of the world: the ground hides who was hit there, and a
/// number in the middle of it would be about nobody.
fn hangs(eye: Option<(&Camera, &GlobalTransform)>, px: f32, world: Vec3, rise: f32) -> Option<Vec2> {
    let (cam, tf) = eye?;
    let up = world.normalize_or_zero();
    // (the ground there faces him; or they stand a little way over the edge of it, and stick out)
    let faces = up.dot(tf.translation()) > world.length() - 2.0;
    faces.then(|| cam.world_to_viewport(tf, world + up * (0.8 + rise)).ok()).flatten().map(|p| p * px)
}

/// `size` is the player's damage-number size setting. Crits are shape-coded as well as
/// gold ("123!", bigger, a burst behind) so they read without color.
fn style_number(dn: &mut DamageNumber, size: f32, words: &mut Query<&mut Sticker>, bursts: &mut Query<&mut Visibility, Without<DamageNumber>>) {
    let v = dn.value.max(1.0);
    let (text, cut, rest, color) = match dn.kind {
        // a big one is bigger, and a sum grows as it is fed
        NumKind::Hit | NumKind::Crit if dn.crit => (figures(v) + "!", LARGE, 0.76 + (v / 300.0).min(0.5), GOLD),
        NumKind::Hit | NumKind::Crit => (figures(v), SMALL, 0.86 + (v / 500.0).min(0.34), CREAM),
        NumKind::Heal => (format!("+{:.0}", dn.value), SMALL, 0.95, MINT),
        NumKind::Dodge => ("DODGE".into(), SMALL, 0.8, SKY),
        NumKind::Block => ("BLOCK".into(), SMALL, 0.8, CREAM),
        NumKind::Immune => ("IMMUNE".into(), SMALL, 0.8, VIOLET),
        NumKind::Overruled => ("OVERRULED".into(), SMALL, 0.95, GOLD),
    };
    dn.wide = text.chars().count() as f32;
    dn.size = rest;
    // (a crit's burst is wider than what is written on it)
    dn.room = if dn.crit { Vec2::new(dn.wide * 9.0 + 14.0, 26.0) * size * rest } else { half(dn.wide, cut * size * rest) };
    if let Ok(mut s) = words.get_mut(dn.words) {
        // the setting changes the type itself, so a number at 200% is as sharp as one at 100%
        let new = Sticker { size: (cut * size).round(), ..Sticker::new(text, cut, color) };
        if *s != new {
            *s = new;
        }
    }
    if let Ok(mut vis) = bursts.get_mut(dn.burst) {
        vis.set_if_neq(if dn.crit { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[allow(clippy::too_many_arguments)]
pub fn claim_numbers(
    mut reader: MessageReader<NumberMsg>,
    save: Res<MetaSave>,
    ui_scale: Res<UiScale>,
    camera: Query<(&Camera, &GlobalTransform), With<PlayerRig>>,
    mut cursor: ResMut<NumberCursor>,
    mut q: Query<&mut DamageNumber>,
    mut words: Query<&mut Sticker>,
    mut bursts: Query<&mut Visibility, Without<DamageNumber>>,
) {
    if reader.is_empty() {
        return;
    }
    let n = q.iter().count();
    if n == 0 {
        return;
    }
    let eye = camera.single().ok();
    let px = 1.0 / ui_scale.0.max(0.01);
    let mode = save.accessibility.numbers;
    let size = save.accessibility.number_size;
    // Full mode merges wide only "at high counts" (§13): once enough of them are in the air, or
    // are about to be. (One blast in a crowd is a crowd of numbers in a single frame.)
    let crowded = (q.iter().filter(|dn| dn.active).count() + reader.len()) as f32 >= n as f32 * NUMBER_CROWDED_FRACTION;
    for msg in reader.read() {
        let damage = matches!(msg.kind, NumKind::Hit | NumKind::Crit);
        let shown = match mode {
            NumberMode::Off => false,
            NumberMode::CritsOnly => !damage || msg.kind == NumKind::Crit,
            NumberMode::Full | NumberMode::Merged => true,
        };
        if !shown {
            continue;
        }
        let Some(here) = hangs(eye, px, msg.pos, 0.0) else { continue };
        // A word said again where it is still hanging is the same word, knocking: a shield
        // that is being hammered reads BLOCK once. Healing by the drop adds up the same way.
        if !damage {
            let near = q.iter_mut().find(|dn| dn.active && dn.kind == msg.kind && dn.world.distance_squared(msg.pos) < NUMBER_MERGE_RADIUS * NUMBER_MERGE_RADIUS);
            if let Some(mut dn) = near {
                dn.value += msg.amount;
                dn.world = (dn.world + msg.pos) / 2.0;
                dn.life = dn.life.max(NUM_LIFE * 0.6);
                dn.grew = 0.0;
                style_number(&mut dn, size, &mut words, &mut bursts);
                continue;
            }
        }
        // Damage merging: fold this hit into a live nearby number of the same family —
        // any live one in reach for Merged/Crits-only (and a crowded Full screen), only a
        // fresh one within 0.3 m / 0.1 s otherwise. In reach is also whatever it would touch on
        // the glass, or, where every blow is to have its own, whatever it would lie right on.
        if damage {
            let (radius, window, elbows) = if mode == NumberMode::Full && !crowded {
                (NUMBER_MERGE_RADIUS_FULL, NUMBER_MERGE_SECS_FULL, 0.5)
            } else {
                (NUMBER_MERGE_RADIUS, f32::MAX, NUMBER_ELBOW_ROOM)
            };
            let mine = half(figures(msg.amount.max(1.0)).len() as f32, SMALL * size);
            let near = q
                .iter_mut()
                .filter(|dn| dn.active && matches!(dn.kind, NumKind::Hit | NumKind::Crit) && dn.max_life - dn.life <= window)
                .filter_map(|dn| {
                    let (off, room) = ((here - dn.at).abs(), (dn.room + mine) * elbows);
                    let close = dn.world.distance_squared(msg.pos) < radius * radius;
                    (close || (off.x < room.x && off.y < room.y)).then(|| (off.length_squared(), close, dn))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, close, mut dn)) = near {
                dn.value += msg.amount;
                dn.struck += if msg.kind == NumKind::Crit { msg.amount } else { 0.0 };
                dn.crit = dn.struck * 2.0 > dn.value;
                dn.kind = if dn.crit { NumKind::Crit } else { NumKind::Hit };
                // (it follows whoever is being hammered; a sum over a crowd stays where it can be read)
                if close {
                    dn.world = (dn.world + msg.pos) / 2.0;
                }
                dn.life = dn.life.max(NUM_LIFE * 0.6); // keep it alive while feeding
                dn.grew = 0.0;
                style_number(&mut dn, size, &mut words, &mut bursts);
                continue;
            }
        }

        cursor.0 = (cursor.0 + 1) % n;
        let at = cursor.0;
        if let Some(mut dn) = q.iter_mut().nth(at) {
            dn.active = true;
            dn.world = msg.pos;
            dn.at = here;
            dn.life = NUM_LIFE;
            dn.max_life = NUM_LIFE;
            dn.value = msg.amount;
            dn.crit = msg.kind == NumKind::Crit;
            dn.struck = if dn.crit { msg.amount } else { 0.0 };
            dn.kind = msg.kind;
            (dn.age, dn.grew) = (0.0, 1.0);
            // each its own way crooked; the shot decides nothing, so the slot does
            dn.lean = ((at as f32 * 2.399).sin() * 43.7).fract();
            style_number(&mut dn, size, &mut words, &mut bursts);
        }
    }
}

pub fn update_numbers(
    time: Res<Time<Real>>,
    ui_scale: Res<UiScale>,
    feel: Res<Feel>,
    camera: Query<(&Camera, &GlobalTransform), With<PlayerRig>>,
    mut q: Query<(&mut DamageNumber, &mut UiTransform, &mut Visibility)>,
    mut bursts: Query<&mut UiTransform, Without<DamageNumber>>,
) {
    let eye = camera.single().ok();
    if eye.is_none() {
        return;
    }
    // (a hitch must not eat a number before anybody has read it)
    let dt = time.delta_secs().min(0.05);
    // The projection is in logical pixels; UiScale multiplies every Val::Px, so undo it or
    // numbers drift away from their enemies at any scale but 100%.
    let px = 1.0 / ui_scale.0.max(0.01);
    for (mut dn, mut tf, mut vis) in &mut q {
        if !dn.active {
            continue;
        }
        let dn = dn.bypass_change_detection();
        dn.life -= dt;
        dn.age += dt;
        dn.grew += dt;
        // thrown up fast, and hanging by the end
        let rise = ease_out(1.0 - dn.life / dn.max_life) * 1.25;
        let Some(screen) = hangs(eye, px, dn.world, rise).filter(|_| dn.life > 0.0) else {
            dn.active &= dn.life > 0.0;
            dn.at = NOWHERE;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        dn.at = screen;
        let lively = feel.shake > 0.0;
        let pop = if lively { overshoot(dn.age / 0.17, 2.8).max(0.0) } else { 1.0 };
        // it jumps when it is added to, and shrinks away at the end rather than fading: the
        // ink would show through the letters
        let jump = if lively && dn.grew < 0.16 { 0.28 * (1.0 - dn.grew / 0.16) } else { 0.0 };
        let gone = (dn.life / 0.13).clamp(0.0, 1.0);
        let scale = dn.size * (pop + jump) * gone;
        let lean = if dn.crit { dn.lean * 0.16 } else { 0.0 };
        *tf = UiTransform {
            translation: Val2::px(screen.x.round() + dn.lean * 10.0 * (1.0 - gone * pop.min(1.0)), screen.y.round()),
            scale: Vec2::splat(scale),
            rotation: Rot2::radians(lean),
        };
        vis.set_if_neq(Visibility::Inherited);
        if dn.crit {
            if let Ok(mut b) = bursts.get_mut(dn.burst) {
                // wide enough for what is written on it, and turning as it lands
                let w = (dn.wide * 21.0 + 34.0) / BURST;
                let new = UiTransform { scale: Vec2::new(w, w.min(1.0) * 0.5 + 0.5), rotation: Rot2::radians(-lean + dn.lean * 0.5 - 0.5 * (1.0 - ease_out(dn.age / 0.2))), ..default() };
                b.set_if_neq(new);
            }
        }
    }
}
