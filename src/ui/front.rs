//! THE FRONT OF HOUSE: what is on screen when nobody is bonking anything. One module a page,
//! and this one, which hires the staff.
//!
//! | page                | module     | what it is                                             |
//! |---------------------|------------|--------------------------------------------------------|
//! | the title           | `title`    | the name, one big button, tape, the TANK CAM           |
//! | the wardrobe        | `wardrobe` | the inside of his ship, suits on hooks                 |
//! | where to            | `route`    | the worlds themselves, on the way home                 |
//! | the tomes           | `shelf`    | a shelf of them                                        |
//! | how it went         | `receipt`  | what comes out of the till                             |
//! | settings            | `settings` | a control panel                                        |
//! | between two of them | `peel`     | tape, for a third of a second                          |
//!
//! What the buttons do is `menus.rs` for all of them; the pages only lay out and draw. The
//! places behind the pages are not UI: `crate::title` and `crate::suits`.
//!
//! Presentation only: not registered in `headless.rs`.

use super::kit::{column, Kit, Motion, Nest, Tape, CREAM, INK, SHEET_PAD};
use super::logo::{Cuttings, Logo, Thud};
use super::menus::{CoopNote, CoopNoteText};
use super::peel::Peel;
use super::scraps::Scraps;
use super::{console, dark, logo, peel, receipt, route, settings, shelf, title};
use crate::net::NetRole;
use crate::AppState;
use bevy::prelude::*;

pub struct FrontPlugin;

impl Plugin for FrontPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cuttings>()
            .init_resource::<Scraps>()
            .init_resource::<Peel>()
            .init_resource::<dark::Reel>()
            .init_resource::<shelf::InHand>()
            .init_resource::<receipt::Remembered>()
            .init_resource::<settings::Hands>()
            .add_message::<Thud>()
            .add_systems(Update, (logo::drop_letters, logo::thuds).chain().run_if(any_with_component::<Logo>))
            .add_systems(Update, (title::slip, title::checklist, title::in_session, title::snore, title::caret, title::jolted).run_if(in_state(AppState::MainMenu)))
            .add_systems(Update, route::eager.run_if(in_state(AppState::PlanetSelect)))
            .add_systems(OnEnter(AppState::InRun), receipt::forget)
            .add_systems(Update, receipt::remember.run_if(in_state(AppState::InRun)))
            .add_systems(Update, receipt::print.run_if(in_state(AppState::Results)))
            .add_systems(Update, (settings::settings_hands, console::follow, console::slide).chain().after(settings::settings_panel).run_if(any_with_component::<settings::SettingsRoot>))
            .add_systems(Update, (peel::peel, dark::walk));
    }
}

/// The whole glass, with nothing on it.
pub fn page() -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }
}

/// Handwriting straight on the glass, for wherever there is only sky behind it.
pub fn chalk(kit: &Kit, words: impl Into<String>, size: f32) -> impl Bundle {
    (Text::new(words), kit.font(&kit.hand, size), TextColor(CREAM), TextShadow { offset: Vec2::new(0.0, size * 0.07), color: INK })
}

/// What a page is called: a strip of tape across its top.
pub fn heading(p: &mut Nest, kit: &Kit, tape: Tape, words: &str) {
    kit.tape(p, tape, words, 30.0, -0.022);
}

/// A note in three: what it says before an address, the address, and the rest of it. (An address
/// has a line to itself. Most notes have none.)
pub fn parts(note: &str) -> [&str; 3] {
    let mut at = 0;
    for line in note.split_inclusive('\n') {
        if line.trim().parse::<std::net::IpAddr>().is_ok() {
            return [note[..at].trim_end(), line.trim(), &note[at + line.len()..]];
        }
        at += line.len();
    }
    [note, "", ""]
}

/// A co-op note on a slip of paper, the address in figures that can be read out over a bad line.
pub fn slip_words(p: &mut Nest, kit: &Kit, note: &str) {
    for (i, words) in parts(note).into_iter().enumerate() {
        let part = (CoopNoteText(i), Node { display: if words.is_empty() { Display::None } else { Display::Flex }, ..default() });
        if i == 1 {
            p.spawn((part, Text::new(words), kit.font(&kit.display, 32.0), TextColor(INK)));
        } else {
            p.spawn((part, kit.print(words, 14.0, INK)));
        }
    }
}

/// While this machine is open to somebody, the address they need is on every page the host
/// walks through (M20: it used to go with the title, the same frame it was written).
pub fn hosting_slip(p: &mut Nest, kit: &Kit, role: &NetRole, note: &CoopNote, at: UiRect) {
    if *role != NetRole::Host || note.0.is_empty() {
        return;
    }
    p.spawn((
        kit.paper(Node { position_type: PositionType::Absolute, left: at.left, right: at.right, top: at.top, bottom: at.bottom, width: Val::Px(330.0), padding: SHEET_PAD, ..column(2.0) }),
        Motion::from(Vec2::new(0.0, -200.0), 0.15).leaning(-0.012),
        ZIndex(5),
    ))
    .with_children(|p| slip_words(p, kit, &note.0));
}
