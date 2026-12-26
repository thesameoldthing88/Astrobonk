//! THE TRAY: what he is carrying, bottom right. Weapons big, each with its level in pips under
//! it and its wait drawn round it like a clock hand; the tomes he brought; and the things he
//! has picked up, small, in the order he found them.

use super::hud::RIM;
use super::kit::{column, hex, row, Kit, Motion, Nest, Sticker, Sweep, CREAM, GOLD, INK};
use super::patches::{Patch, Sign};
use crate::config::{MAX_WEAPON_LEVEL, WEAPON_SLOTS};
use crate::content::items::ItemKind;
use crate::content::palettes::Palette;
use crate::content::tomes::TomeKind;
use crate::content::weapons::WeaponKind;
use crate::content::Rarity;
use crate::player::LocalPlayer;
use crate::run::PlayerState;
use crate::save::MetaSave;
use bevy::prelude::*;

/// How far the tray stands off the bottom of the screen: the XP line runs under it.
pub const LIFT: f32 = 17.0;
const WEAPON: f32 = 58.0;
const TOME: f32 = 34.0;
const ITEM: f32 = 30.0;
/// A wait shorter than this is a rhythm, not a wait: no sweep, or the tray would strobe.
const WORTH_SHOWING: f32 = 0.7;

#[derive(Component)]
pub struct Tray;
/// The weapon in this slot.
#[derive(Component)]
pub struct Slot(usize);

pub fn spawn(root: &mut Nest) {
    root.spawn((
        Tray,
        super::Taken,
        super::hud::LowHud,
        Node { position_type: PositionType::Absolute, right: Val::Px(RIM - 2.0), bottom: Val::Px(LIFT), max_width: Val::Percent(45.0), align_items: AlignItems::FlexEnd, ..column(5.0) },
    ));
}

/// What the tray was last laid out from: it is only laid again when this changes.
#[derive(PartialEq)]
pub struct Packed {
    tray: Entity,
    weapons: Vec<(WeaponKind, u32)>,
    tomes: Vec<(TomeKind, u32)>,
    items: Vec<(ItemKind, u32, Rarity)>,
    /// Dead Man's Tether has paid out: it is only a rope now.
    tether_spent: bool,
    palette: Palette,
}

pub fn update_tray(mut commands: Commands, kit: Res<Kit>, save: Res<MetaSave>, q_ps: Query<&PlayerState, With<LocalPlayer>>, q_tray: Query<Entity, With<Tray>>, mut cache: Local<Option<Packed>>) {
    let (Ok(ps), Ok(tray)) = (q_ps.single(), q_tray.single()) else { return };
    let new = Packed {
        tray,
        weapons: ps.weapons.iter().map(|w| (w.kind, w.level)).collect(),
        tomes: ps.tomes(&save),
        items: ps.items.iter().map(|s| (s.kind, s.count(), s.best())).collect(),
        tether_spent: ps.tether_used,
        palette: save.accessibility.palette,
    };
    if cache.as_ref() == Some(&new) {
        return;
    }
    // what was not here a moment ago arrives; the rest was never away
    let old = cache.replace(new);
    let (Some(now), before) = (cache.as_ref(), old.filter(|o| o.tray == tray)) else { return };
    let arriving = |is_new: bool| if is_new && before.is_some() { Motion::slap(0.0, 0.0) } else { Motion::default() };
    commands.entity(tray).despawn_related::<Children>().with_children(|p| {
        if !now.items.is_empty() {
            // it grows upwards: what he has had longest stays where it was, next to the weapons
            p.spawn(Node { flex_wrap: FlexWrap::WrapReverse, justify_content: JustifyContent::FlexEnd, row_gap: Val::Px(4.0), ..row(5.0) }).with_children(|p| {
                for (kind, n, best) in &now.items {
                    let had = before.as_ref().and_then(|b| b.items.iter().find(|i| i.0 == *kind)).is_some_and(|i| i.1 >= *n && i.2 == *best);
                    let spent = *kind == ItemKind::DeadMansTether && now.tether_spent;
                    item(p, &kit, *kind, *n, *best, now.palette, spent, arriving(!had));
                }
            });
        }
        p.spawn(Node { align_items: AlignItems::FlexEnd, ..row(7.0) }).with_children(|p| {
            if !now.tomes.is_empty() {
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::FlexEnd, align_items: AlignItems::FlexEnd, row_gap: Val::Px(3.0), ..row(3.0) }).with_children(|p| {
                    for (kind, rank) in &now.tomes {
                        tome(p, &kit, *kind, *rank);
                    }
                });
            }
            for i in 0..WEAPON_SLOTS.max(now.weapons.len()) {
                match now.weapons.get(i) {
                    Some((kind, level)) => {
                        let had = before.as_ref().is_some_and(|b| b.weapons.get(i) == Some(&(*kind, *level)));
                        weapon(p, &kit, i, *kind, *level, arriving(!had));
                    }
                    None => hook(p, &kit),
                }
            }
        });
    });
}

/// A small number stuck on the corner of a patch.
fn corner_number(p: &mut Nest, n: impl Into<String>, size: f32, color: Color) {
    p.spawn(Node { position_type: PositionType::Absolute, right: Val::Px(-2.0), bottom: Val::Px(-5.0), ..default() }).with_children(|p| {
        p.spawn(Sticker::new(n, size, color));
    });
}

/// A thing he picked up: a ring of its grade round it, and how many.
#[allow(clippy::too_many_arguments)]
fn item(p: &mut Nest, kit: &Kit, kind: ItemKind, n: u32, best: Rarity, palette: Palette, spent: bool, motion: Motion) {
    p.spawn((Node { width: Val::Px(ITEM), height: Val::Px(ITEM), flex_shrink: 0.0, ..default() }, motion)).with_children(|p| {
        if best != Rarity::Common {
            p.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(-2.0), top: Val::Px(-2.0), width: Val::Px(ITEM + 4.0), height: Val::Px(ITEM + 4.0), border: UiRect::all(Val::Px(3.0)), border_radius: BorderRadius::MAX, ..default() },
                BorderColor::all(best.color(palette)),
            ));
        }
        let (node, mut img) = kit.patch(Patch::Item(kind), ITEM);
        if spent {
            img.color = Color::srgb(0.42, 0.42, 0.5);
        }
        p.spawn((node, img));
        if n > 1 {
            corner_number(p, n.to_string(), 14.0, CREAM);
        }
    });
}

fn tome(p: &mut Nest, kit: &Kit, kind: TomeKind, rank: u32) {
    p.spawn(Node { width: Val::Px(TOME), height: Val::Px(TOME), flex_shrink: 0.0, margin: UiRect::bottom(Val::Px(4.0)), ..default() }).with_children(|p| {
        p.spawn(kit.patch(Patch::Tome(kind), TOME));
        corner_number(p, rank.to_string(), 14.0, GOLD);
    });
}

fn weapon(p: &mut Nest, kit: &Kit, i: usize, kind: WeaponKind, level: u32, motion: Motion) {
    p.spawn((Slot(i), Node { align_items: AlignItems::Center, flex_shrink: 0.0, ..column(1.0) }, motion)).with_children(|p| {
        p.spawn(Node { width: Val::Px(WEAPON), height: Val::Px(WEAPON), ..default() }).with_children(|p| {
            p.spawn(kit.patch(Patch::Weapon(kind), WEAPON));
            // over the picture but inside the rim, so the stitching always shows
            let inset = WEAPON * 0.115;
            p.spawn((
                Sweep::shadow(),
                Node { position_type: PositionType::Absolute, left: Val::Px(inset), top: Val::Px(inset), right: Val::Px(inset), bottom: Val::Px(inset), border_radius: BorderRadius::MAX, ..default() },
            ));
        });
        pips(p, level, kind, 6.0);
    });
}

/// How far along it is: seven pips, or one star for the thing they were counting towards.
pub fn pips(p: &mut Nest, level: u32, kind: WeaponKind, size: f32) {
    let evolved = !WeaponKind::BASE.contains(&kind);
    p.spawn((
        Node { padding: UiRect::axes(Val::Px(size * 0.45), Val::Px(size * 0.3)), border_radius: BorderRadius::MAX, height: Val::Px(size * 1.7), justify_content: JustifyContent::Center, ..row(size * 0.22) },
        BackgroundColor(INK.with_alpha(0.88)),
    ))
    .with_children(|p| {
        if evolved {
            // the stars of a thing that is finished
            for w in [size * 0.9, size * 1.3, size * 0.9] {
                p.spawn((Node { width: Val::Px(w), height: Val::Px(w), border_radius: BorderRadius::all(Val::Px(1.0)), ..default() }, BackgroundColor(GOLD), UiTransform::from_rotation(Rot2::degrees(45.0))));
            }
            return;
        }
        for i in 0..MAX_WEAPON_LEVEL {
            let on = i < level;
            p.spawn((Node { width: Val::Px(size), height: Val::Px(size), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(if on { GOLD } else { hex(0x55557F) })));
        }
    });
}

/// Nothing here yet: an empty hook, faint enough to forget.
fn hook(p: &mut Nest, kit: &Kit) {
    p.spawn(Node { align_items: AlignItems::Center, flex_shrink: 0.0, height: Val::Px(WEAPON + 11.0), ..column(1.0) }).with_children(|p| {
        let (n, mut img) = kit.patch(Patch::Sign(Sign::Hoop), WEAPON * 0.86);
        img.color = Color::WHITE.with_alpha(0.26);
        p.spawn((Node { margin: UiRect::top(Val::Px(WEAPON * 0.07)), ..n }, img));
    });
}

/// It has come round and he has it again (`worlds::pebble::round`): the patch jumps, and so does the hand
/// that was going round it.
pub fn caught_tray(mut caught: MessageReader<crate::worlds::pebble::round::Caught>, me: Query<(Entity, &PlayerState), With<LocalPlayer>>, mut slots: Query<(&Slot, &mut Motion)>) {
    let Ok((me, ps)) = me.single() else { return caught.clear() };
    for c in caught.read().filter(|c| c.who == me) {
        for (_, mut m) in slots.iter_mut().filter(|(s, _)| ps.weapons.get(s.0).is_some_and(|w| w.kind == c.weapon)) {
            m.punch(0.55);
        }
    }
}

/// Draw the wait back off each weapon.
pub fn sweep_tray(q_ps: Query<&PlayerState, With<LocalPlayer>>, slots: Query<(&Slot, &Children)>, kids: Query<&Children>, mut sweeps: Query<&mut Sweep>) {
    let Ok(ps) = q_ps.single() else { return };
    let haste = ps.attack_speed();
    for (slot, mine) in &slots {
        let Some(w) = ps.weapons.get(slot.0) else { continue };
        let whole = w.kind.def().cooldown;
        let left = if whole / haste < WORTH_SHOWING { 0.0 } else { (w.cd / whole).clamp(0.0, 1.0) };
        // a sixty-fourth at a time: finer than the eye, coarser than every frame
        let left = (left * 64.0).ceil() / 64.0;
        for e in mine.iter().flat_map(|k| kids.get(k).ok()).flatten() {
            if let Ok(mut s) = sweeps.get_mut(*e) {
                if s.left != left {
                    s.left = left;
                }
            }
        }
    }
}
