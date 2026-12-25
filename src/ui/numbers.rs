//! DAMAGE NUMBERS: a fixed pool of small stickers, thrown up where the hit landed. Each pops,
//! settles, drifts up and is gone; a crit is bigger, crooked, and has a burst behind it.
//! Nearby rapid hits MERGE into a running sum, which jumps each time it grows, so swarm fights
//! stay readable instead of becoming number confetti. How much merges, which numbers show at
//! all and how big they are is the player's call (§13: Full / Merged-only / Crits-only / Off
//! + size).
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
                    crit: false,
                    kind: NumKind::Hit,
                    age: 0.0,
                    grew: 0.0,
                    size: 1.0,
                    lean: 0.0,
                    wide: 1.0,
                    words,
                    burst,
                });
            }
        });
    commands.init_resource::<NumberCursor>();
}

/// `size` is the player's damage-number size setting. Crits are shape-coded as well as
/// gold ("123!", bigger, a burst behind) so they read without color.
fn style_number(dn: &mut DamageNumber, size: f32, words: &mut Query<&mut Sticker>, bursts: &mut Query<&mut Visibility, Without<DamageNumber>>) {
    let v = dn.value.max(1.0);
    let (text, cut, rest, color) = match dn.kind {
        // a big one is bigger, and a sum grows as it is fed
        NumKind::Hit | NumKind::Crit if dn.crit => (format!("{v:.0}!"), LARGE, 0.76 + (v / 300.0).min(0.5), GOLD),
        NumKind::Hit | NumKind::Crit => (format!("{v:.0}"), SMALL, 0.86 + (v / 500.0).min(0.34), CREAM),
        NumKind::Heal => (format!("+{:.0}", dn.value), SMALL, 0.95, MINT),
        NumKind::Dodge => ("DODGE".into(), SMALL, 0.8, SKY),
        NumKind::Block => ("BLOCK".into(), SMALL, 0.8, CREAM),
        NumKind::Immune => ("IMMUNE".into(), SMALL, 0.8, VIOLET),
    };
    dn.wide = text.chars().count() as f32;
    dn.size = rest;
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

pub fn claim_numbers(
    mut reader: MessageReader<NumberMsg>,
    save: Res<MetaSave>,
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
    let mode = save.accessibility.numbers;
    let size = save.accessibility.number_size;
    // Full mode merges wide only "at high counts" (§13): once enough of them are in the air.
    let crowded = q.iter().filter(|dn| dn.active).count() as f32 >= n as f32 * NUMBER_CROWDED_FRACTION;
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
        // fresh one within 0.3 m / 0.1 s otherwise.
        if damage {
            let (radius, window) = if mode == NumberMode::Full && !crowded {
                (NUMBER_MERGE_RADIUS_FULL, NUMBER_MERGE_SECS_FULL)
            } else {
                (NUMBER_MERGE_RADIUS, f32::MAX)
            };
            let near = q.iter_mut().find(|dn| {
                dn.active
                    && matches!(dn.kind, NumKind::Hit | NumKind::Crit)
                    && dn.max_life - dn.life <= window
                    && dn.world.distance_squared(msg.pos) < radius * radius
            });
            if let Some(mut dn) = near {
                dn.value += msg.amount;
                dn.crit |= msg.kind == NumKind::Crit;
                if dn.crit {
                    dn.kind = NumKind::Crit;
                }
                dn.world = (dn.world + msg.pos) / 2.0;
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
            dn.life = NUM_LIFE;
            dn.max_life = NUM_LIFE;
            dn.value = msg.amount;
            dn.crit = msg.kind == NumKind::Crit;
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
    let Ok((cam, cam_tf)) = camera.single() else { return };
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
        let up = dn.world.normalize_or_zero();
        // thrown up fast, and hanging by the end
        let rise = ease_out(1.0 - dn.life / dn.max_life) * 1.25;
        let screen = if dn.life > 0.0 { cam.world_to_viewport(cam_tf, dn.world + up * (0.8 + rise)).ok() } else { None };
        let Some(screen) = screen else {
            dn.active &= dn.life > 0.0;
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        let lively = feel.shake > 0.0;
        let pop = if lively { overshoot(dn.age / 0.17, 2.8).max(0.0) } else { 1.0 };
        // it jumps when it is added to, and shrinks away at the end rather than fading: the
        // ink would show through the letters
        let jump = if lively && dn.grew < 0.16 { 0.28 * (1.0 - dn.grew / 0.16) } else { 0.0 };
        let gone = (dn.life / 0.13).clamp(0.0, 1.0);
        let scale = dn.size * (pop + jump) * gone;
        let lean = if dn.crit { dn.lean * 0.16 } else { 0.0 };
        *tf = UiTransform {
            translation: Val2::px((screen.x * px).round() + dn.lean * 10.0 * (1.0 - gone * pop.min(1.0)), (screen.y * px).round()),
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
