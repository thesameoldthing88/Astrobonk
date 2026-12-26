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

use super::kit::{column, Kit, Motion, Nest, Script, Tape, CREAM, INK, SHEET_PAD};
use super::logo::{Cuttings, Logo, Thud};
use super::menus::{CoopNote, CoopNoteText};
use super::patches::{Patch, Sign};
use super::peel::Peel;
use super::scraps::Scraps;
use super::{console, dark, dial, hands, leg, logo, peel, receipt, route, settings, shelf, title};
use crate::content::quests::Reward;
use crate::net::NetRole;
use crate::AppState;
use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;

pub struct FrontPlugin;

impl Plugin for FrontPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Cuttings>()
            .init_resource::<Scraps>()
            .init_resource::<Peel>()
            .init_resource::<dark::Reel>()
            .init_resource::<leg::Marbles>()
            .init_resource::<shelf::InHand>()
            .init_resource::<receipt::Remembered>()
            .init_resource::<settings::Hands>()
            .init_resource::<hands::Asking>()
            .add_message::<Thud>()
            .add_systems(Update, (logo::drop_letters, logo::thuds).chain().run_if(any_with_component::<Logo>))
            .add_systems(Update, (title::slip, title::checklist, title::in_session, title::snore, title::caret, title::jolted).run_if(in_state(AppState::MainMenu)))
            .add_systems(Update, title::make_way.run_if(in_state(AppState::MainMenu)).run_if(resource_exists::<crate::title::Flight>))
            .add_systems(Update, (dial::hand_over, dial::punch.run_if(in_sight)).run_if(in_state(AppState::MainMenu)))
            .add_systems(Update, (route::eager, route::redeal).run_if(in_state(crate::camp::page::Page::Chart)))
            .add_systems(OnEnter(AppState::InRun), receipt::forget)
            .add_systems(Update, receipt::remember.run_if(in_state(AppState::InRun)))
            .add_systems(Update, (receipt::print, receipt::redeal).run_if(in_state(AppState::Results)))
            // (always: whoever has been asked for a key must be let go when the panel is taken away)
            .add_systems(Update, hands::ask.after(settings::settings_panel))
            .add_systems(Update, (settings::settings_hands, console::follow, console::slide, hands::sticks).chain().after(hands::ask).run_if(any_with_component::<settings::SettingsRoot>))
            .add_systems(PostUpdate, hands::fill.before(bevy::ui::UiSystems::Prepare).before(VisibilitySystems::VisibilityPropagate).run_if(any_with_component::<hands::Slot>))
            // (the hole does not open behind the note about it)
            .add_systems(Update, (peel::peel, dark::walk.after(crate::curtain::wait_in_the_dark), leg::draw));
    }
}

/// Run-condition of a page's own buttons and keys: there is something to see. The first time on a
/// new machine the dark lasts a few seconds, everybody presses something in it, and nobody means
/// the button that happens to be there (one of them quits).
pub fn in_sight(curtain: Option<Res<crate::curtain::Curtain>>) -> bool {
    !curtain.is_some_and(|c| c.is_dark())
}

/// The whole glass, with nothing on it.
pub fn page() -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }
}

/// Handwriting straight on the glass, for wherever there is only sky behind it.
pub fn chalk(kit: &Kit, words: impl Into<String>, size: f32) -> impl Bundle {
    (Text::new(words), kit.font(&kit.hand, size), TextColor(CREAM), TextShadow { offset: Vec2::new(0.0, size * 0.07), color: INK })
}

/// What a quest is done for, as a patch.
pub fn prize(r: Reward) -> Patch {
    match r {
        Reward::Silver(_) => Patch::Sign(Sign::Silver),
        Reward::UnlockSuit(k) => Patch::Head(k),
        Reward::UnlockWeapon(w) => Patch::Weapon(w),
        Reward::TomeSlot => Patch::Sign(Sign::Pocket),
        // (until it has a patch of its own: some of them do come out of a tin)
        Reward::Hat(_) => Patch::Sign(Sign::Lunch),
    }
}

/// What a page is called: a strip of tape across its top.
pub fn heading(p: &mut Nest, kit: &Kit, tape: Tape, words: &str) {
    kit.tape(p, tape, words, 30.0, -0.022);
}

/// A note in four: what it says before an address, the address, the others that might be the one
/// (a machine with a VPN has several, and does not know which of them a friend can reach), and
/// the rest of it. Most notes have only the first.
pub fn parts(note: &str) -> [String; 4] {
    let mut at = 0;
    for line in note.split_inclusive('\n') {
        let mut found = line.split(" or ").map(str::trim);
        if found.clone().all(|a| crate::net::parse_address(a).is_some()) {
            let first = found.next().unwrap_or_default().to_string();
            let others = found.collect::<Vec<_>>().join(" or ");
            let others = if others.is_empty() { others } else { format!("If nobody answers there: {others}.") };
            return [note[..at].trim_end().to_string(), first, others, note[at + line.len()..].to_string()];
        }
        at += line.len();
    }
    [note.to_string(), String::new(), String::new(), String::new()]
}

/// How wide a slip of paper with a co-op note on it is.
pub const SLIP: f32 = 330.0;

/// How large the address is written on it: it is going to be read out over a bad line, but with a
/// port behind it it is half as long again.
pub fn figures(kit: &Kit, address: &str) -> f32 {
    kit.fitting(Script::Display, address, 32.0, SLIP - 50.0)
}

/// A co-op note on a slip of paper.
pub fn slip_words(p: &mut Nest, kit: &Kit, note: &str) {
    for (i, words) in parts(note).into_iter().enumerate() {
        let part = (CoopNoteText(i), Node { display: if words.is_empty() { Display::None } else { Display::Flex }, ..default() });
        if i == 1 {
            p.spawn((part, kit.font(&kit.display, figures(kit, &words)), Text::new(words), TextColor(INK)));
        } else {
            p.spawn((part, kit.print(words, 14.0, INK)));
        }
    }
}

/// While this machine is open to somebody, the address they need is on every page the host
/// walks through (M20: it used to go with the title, the same frame it was written).
pub fn hosting_slip(p: &mut Nest, kit: &Kit, role: &NetRole, note: &CoopNote, at: UiRect) {
    if *role != NetRole::Host || note.words.is_empty() {
        return;
    }
    p.spawn((
        super::Taken,
        kit.paper(Node { position_type: PositionType::Absolute, left: at.left, right: at.right, top: at.top, bottom: at.bottom, width: Val::Px(SLIP), padding: SHEET_PAD, ..column(2.0) }),
        Motion::from(Vec2::new(0.0, -200.0), 0.15).leaning(-0.012),
        ZIndex(5),
    ))
    .with_children(|p| slip_words(p, kit, &note.words));
}
