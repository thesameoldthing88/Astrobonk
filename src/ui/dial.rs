//! AN ADDRESS WITHOUT A KEYBOARD. The strip an address is typed on (`title::join_card`) comes out of
//! a label maker, and whoever sits there with a pad is handed the label maker: twelve keys, laid out
//! like a telephone's, and two big ones to rub out and to paste. The finger goes over them as over
//! anything else, the pad's left button rubs out from wherever it is, and its big button calls.
//! Whoever touches a key of a keyboard has it put away again: he has better keys than these.
//!
//! What is written is [`JoinAddr`]'s, whoever writes it: these keys, or `menus::join_addr_input`.

use super::finger::{Finger, First};
use super::kit::{column, hex, row, Kit, Motion, Nest, Tactile, CREAM, GOLD, INK};
use super::menus::{paste, CoopNote, JoinAddr, JoinAddrText, JoinOpen};
use crate::audio::Desk;
use crate::input::{Act, Acts};
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue};
use bevy::prelude::*;

#[derive(Component)]
pub struct Dial;

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum DialKey {
    Write(char),
    RubOut,
    Paste,
}

/// As on a telephone, where a thumb knows them; the dot and the colon where that has its star and
/// its hash.
const KEYS: [[char; 3]; 4] = [['1', '2', '3'], ['4', '5', '6'], ['7', '8', '9'], ['.', '0', ':']];
const KEY: Vec2 = Vec2::new(103.0, 45.0);
const GAP: f32 = 6.0;
/// The two on the right, each as high as two of the others.
const WIDE: f32 = 166.0;

/// `known`: there is an address on the strip already that somebody has answered to, and the first
/// thing he wants is to call it. If not, it is to write one.
pub fn dial(p: &mut Nest, kit: &Kit, known: bool, there: bool) {
    let body = Node {
        padding: UiRect { left: Val::Px(13.0), right: Val::Px(13.0), top: Val::Px(12.0), bottom: Val::Px(15.0) },
        display: if there { Display::Flex } else { Display::None },
        flex_shrink: 0.0,
        ..row(GAP)
    };
    p.spawn((Dial, kit.slate(body), UiTransform::from_rotation(Rot2::radians(-0.008)))).with_children(|p| {
        p.spawn(column(GAP)).with_children(|p| {
            for line in KEYS {
                p.spawn(row(GAP)).with_children(|p| {
                    for c in line {
                        let mut k = key(p, DialKey::Write(c), KEY, CREAM, |p| {
                            // (a dot has to be seen from a sofa)
                            let size = if c.is_ascii_digit() { 25.0 } else { 36.0 };
                            p.spawn((Text::new(c), kit.font(&kit.display, size), TextColor(INK), TextLayout::new_with_no_wrap()));
                        });
                        if c == '1' && !known {
                            k.insert(First::default());
                        }
                    }
                });
            }
        });
        p.spawn(column(GAP)).with_children(|p| {
            let size = Vec2::new(WIDE, KEY.y * 2.0 + GAP);
            for (k, words, color) in [(DialKey::RubOut, "RUB OUT", GOLD), (DialKey::Paste, "PASTE", CREAM)] {
                key(p, k, size, color, |p| {
                    p.spawn(Node { align_items: AlignItems::Center, ..column(5.0) }).with_children(|p| {
                        p.spawn((Text::new(words), kit.font(&kit.display, 17.0), TextColor(INK), TextLayout::new_with_no_wrap()));
                        if k == DialKey::RubOut {
                            kit.key(p, Act::Again, 14.0);
                        }
                    });
                });
            }
        });
    });
}

/// One of them, on its spring.
fn key<'a>(p: &'a mut Nest, k: DialKey, size: Vec2, color: Color, inside: impl FnOnce(&mut Nest)) -> EntityCommands<'a> {
    let mut button = p.spawn((k, Button, Tactile, Node { width: Val::Px(size.x), height: Val::Px(size.y), flex_shrink: 0.0, ..default() }));
    button.with_children(|p| {
        p.spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                border: UiRect { left: Val::Px(2.5), right: Val::Px(2.5), top: Val::Px(2.5), bottom: Val::Px(6.0) },
                border_radius: BorderRadius::all(Val::Px(11.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(color),
            BorderColor::all(hex(0x0E0E24)),
            Motion::default(),
        ))
        .with_children(inside);
    });
    button
}

/// On the glass as long as there is a pad in his hand. (The finger that was on one of them goes
/// with them: the next thing to it is the button that says no, and ENTER behind the address he had
/// typed was that.)
pub(super) fn hand_over(acts: Res<Acts>, mut finger: ResMut<Finger>, mut dials: Query<&mut Node, With<Dial>>) {
    let there = if acts.on_pad() { Display::Flex } else { Display::None };
    for mut n in &mut dials {
        if n.display != there {
            n.display = there;
            if !acts.on_pad() {
                finger.put_down();
            }
        }
    }
}

/// What the keys do. (Every figure has a note of its own, as on a telephone: he hears that he has
/// struck the wrong one.)
pub(super) fn punch(
    acts: Res<Acts>,
    open: Res<JoinOpen>,
    desk: Res<Desk>,
    keys: Query<(&Interaction, &DialKey), Changed<Interaction>>,
    mut addr: ResMut<JoinAddr>,
    mut note: ResMut<CoopNote>,
    mut strip: Query<&mut Motion, With<JoinAddrText>>,
) {
    if !open.0 {
        return;
    }
    let struck = keys.iter().filter(|(i, _)| **i == Interaction::Pressed).map(|(_, k)| *k);
    let rub = acts.just(Act::Again).then_some(DialKey::RubOut);
    for k in struck.chain(rub) {
        let was = addr.0.len();
        let (sfx, pitch) = match k {
            DialKey::Write(c) => {
                addr.write(c);
                note.clear();
                (Sfx::Click, c.to_digit(10).map_or(9.0, |d| d as f32 * 0.8 - 2.0))
            }
            DialKey::RubOut => {
                addr.rub_out();
                note.clear();
                (if was > 0 { Sfx::Click } else { Sfx::Deny }, -7.0)
            }
            DialKey::Paste => (if paste(&mut addr, &mut note) { Sfx::Click } else { Sfx::Deny }, 0.0),
        };
        desk.say(Cmd::Play(Cue { pitch: if sfx == Sfx::Deny { 0.0 } else { pitch }, ..Cue::new(sfx) }));
        for mut m in &mut strip {
            m.punch(0.22);
        }
    }
}
