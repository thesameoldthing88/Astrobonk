//! WHO IS THERE. In a squad the camp is where one waits for the others, and nobody has to stand in a
//! menu for it. What one has to know for that hangs at the top left of the glass: every helmet that has
//! come, which of them are ready to go (`door::Ready`), and, for as long as the host's ship is open to
//! somebody else, the address that a friend has to type. The same on every machine, but for the address:
//! that is the host's.
//!
//! Alone there is nothing of it.

use super::door::Ready;
use crate::content::characters::SuitKind;
use crate::milo::Face;
use crate::net::{MyPlayerId, NetRole, MAX_PLAYERS};
use crate::run::RunState;
use crate::ui::coop_hud::{squad_view, Squad};
use crate::ui::front::hosting_slip;
use crate::ui::hud::RIM;
use crate::ui::kit::{column, row, Kit, Motion, Sticker, CREAM, MINT};
use crate::ui::menus::CoopNote;
use crate::ui::visor::Visor;
use crate::ui::Taken;
use bevy::prelude::*;

const FACE: f32 = 46.0;

#[derive(Component)]
pub struct Porch;
/// The nth of them: his row, his helmet, and what there is to say about him.
#[derive(Component)]
pub struct Seat(usize);
#[derive(Component)]
pub struct Head(usize);
#[derive(Component)]
pub struct Says(usize);

/// Of whom, in the order of their numbers.
struct Guest {
    pid: u8,
    suit: SuitKind,
    ready: bool,
    me: bool,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn wait(
    mut commands: Commands,
    (role, mine, run, ready): (Res<NetRole>, Res<MyPlayerId>, Res<RunState>, Res<Ready>),
    over: Res<State<super::page::Over>>,
    (kit, note): (Res<Kit>, Res<CoopNote>),
    squad: Squad,
    me: Query<&crate::run::PlayerState, With<crate::player::LocalPlayer>>,
    porch: Query<Entity, With<Porch>>,
    mut seats: Query<(&Seat, &mut Node)>,
    mut heads: Query<(&Head, &mut Visor)>,
    mut says: Query<(&Says, &mut Sticker)>,
    mut told: Local<String>,
) {
    let open = role.is_networked() && super::here(Some(run)) && *over.get() == super::page::Over::Nothing;
    if !open || (!porch.is_empty() && *told != note.words) {
        for e in &porch {
            commands.entity(e).despawn();
        }
        return;
    }
    if porch.is_empty() {
        *told = note.words.clone();
        let whole = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
        commands.spawn((Porch, whole, Pickable::IGNORE)).with_children(|p| {
            p.spawn((Taken, Node { position_type: PositionType::Absolute, left: Val::Px(RIM), top: Val::Px(RIM - 2.0), align_items: AlignItems::FlexStart, ..column(5.0) }, Motion::from(Vec2::new(-260.0, 0.0), 0.2))).with_children(|p| {
                for i in 0..MAX_PLAYERS {
                    p.spawn((Seat(i), Node { display: Display::None, ..row(8.0) })).with_children(|p| {
                        p.spawn((Head(i), Visor::new(SuitKind::Buzz, FACE)));
                        p.spawn((Says(i), Sticker::new("", 15.0, CREAM)));
                    });
                }
            });
            hosting_slip(p, &kit, &role, &note, UiRect { right: Val::Px(RIM), top: Val::Px(RIM), ..UiRect::AUTO });
        });
        return;
    }
    let (my_id, mates) = squad_view(&role, &mine, &squad);
    let mut all: Vec<Guest> = mates.iter().map(|m| Guest { pid: m.pid, suit: m.hero, ready: ready.is(m.pid), me: false }).collect();
    if let (Some(pid), Ok(ps)) = (my_id, me.single()) {
        all.push(Guest { pid, suit: ps.character, ready: ready.is(pid), me: true });
    }
    all.sort_by_key(|g| g.pid);
    for (seat, mut node) in &mut seats {
        let show = if all.get(seat.0).is_some() { Display::Flex } else { Display::None };
        if node.display != show {
            node.display = show;
        }
    }
    for (head, mut v) in &mut heads {
        let Some(g) = all.get(head.0) else { continue };
        let face = if g.ready { Face::Glee } else { Face::Open };
        if (v.suit, v.face) != (g.suit, face) {
            (v.suit, v.face) = (g.suit, face);
        }
    }
    for (word, mut s) in &mut says {
        let Some(g) = all.get(word.0) else { continue };
        let who = if g.me { "you".to_string() } else { format!("P{} {}", g.pid + 1, g.suit.def().name) };
        Sticker::say(&mut s, if g.ready { format!("{who}: READY") } else { who });
        Sticker::paint(&mut s, if g.ready { MINT } else { CREAM });
    }
}
