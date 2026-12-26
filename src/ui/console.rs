//! THE CONTROL PANEL: what the settings look like. A sheet of metal screwed to the wall of the
//! capsule, with a fader for whatever there is more or less of, a switch and a lamp for
//! whatever is on or off, and a window with two arrows for whatever has a name. What there is
//! to set, and what setting it does, is the table in `settings.rs`.
//!
//! It is laid out once a page. After that everything on it moves where it stands ([`follow`]):
//! a fader that was taken down and put up again under your hand would not be a fader.

use super::finger::{Finger, First, Spot};
use super::hands::{self, Asking};
use super::kit::{column, hex, legible, row, say, Dim, Kit, Meter, Motion, Nest, Sticker, Tactile, Tape, CREAM, GOLD, INK, MINT, PINK, SKY, VIOLET};
use super::scraps::Scraps;
use super::settings::{effective_ui_scale, Hands, Kind, Setting, SettingsClose, SettingsRoot, SettingsStep, SettingsTab, SettingsTabBtn};
use super::{overlay_root, FitToScreen};
use crate::content::palettes::Palette;
use crate::content::Rarity;
use crate::input::Act;
use crate::net::NetRole;
use crate::save::{MetaSave, NumberMode};
use bevy::prelude::*;
use bevy::text::LineHeight;
use bevy::ui::RelativeCursorPosition;

/// The panel. One size for every page, or the tabs would jump under the pointer.
const PANEL: Vec2 = Vec2::new(1000.0, 560.0);
const SIDE: f32 = 196.0;
/// How much of a page is for the rows, and for the window under them. (What is left of the panel
/// when DONE has its line: a page that wants more pushes it off the metal.)
const PAGE: f32 = 380.0;
/// All there is, where a page has no words over it but one line (`hands.rs` has a table to lay out).
pub const ROOM: f32 = 384.0;
/// How long a fader's slot is, and how wide its cap.
const GROOVE: f32 = 236.0;
const CAP: f32 = 25.0;
/// The keys at either end of it.
const KEY: f32 = 33.0;
const SWITCH: Vec2 = Vec2::new(80.0, 36.0);
/// Glass with nothing lit behind it.
const GLASS: Color = hex(0x11112A);
const SLOT: Color = hex(0x2B2B57);

/// Every page has a light of its own.
fn light(tab: SettingsTab) -> (Tape, Color) {
    match tab {
        SettingsTab::General => (Tape::Mint, MINT),
        SettingsTab::Display => (Tape::Sky, SKY),
        SettingsTab::Hands => (Tape::Gold, GOLD),
        SettingsTab::Feel => (Tape::Of(hex(0xF08B3E)), hex(0xFFA85C)),
        SettingsTab::Vision => (Tape::Violet, VIOLET.mix(&Color::WHITE, 0.2)),
        SettingsTab::Assist => (Tape::Pink, PINK),
    }
}

/// What he has written on the metal, beside each.
fn aside(tab: SettingsTab) -> &'static str {
    match tab {
        SettingsTab::General => "turn the music right\ndown and you can\nhear me humming.",
        SettingsTab::Display => "bigger is not braver.\nit is bigger, though.",
        SettingsTab::Hands => "whoever put the brake\nnext to the horn\nwas having a day.",
        SettingsTab::Feel => "loose is good.\ntoo loose is a satellite.",
        SettingsTab::Vision => "if anything on this glass\nhurts your eyes, change it.\nthat's an order.",
        SettingsTab::Assist => "a handrail is not cheating.\nit's a handrail.",
    }
}

/// The part that is another one on every page.
#[derive(Component)]
pub struct Page;

/// One of the two strips every tab has: the lit one, and the one it shows the rest of the time.
#[derive(Component)]
pub struct TabFace {
    tab: SettingsTab,
    lit: bool,
}

/// What is behind a row: it lights up under the finger, for which it is all one thing.
#[derive(Component)]
pub struct Band(pub usize);

/// What a fader runs in. `Interaction::Pressed` on it is a hand on the fader.
#[derive(Component)]
pub struct Groove(pub Setting);

impl Groove {
    /// How far along the fader is for a pointer this far across the slot (-0.5 to 0.5): it is
    /// the middle of the cap that is being held.
    pub fn along(across: f32) -> f32 {
        (((across + 0.5) * GROOVE - CAP * 0.5) / (GROOVE - CAP)).clamp(0.0, 1.0)
    }
}

#[derive(Component)]
pub struct Tube(Setting);

#[derive(Component)]
pub struct Readout(Setting);

/// The cap of a fader or of a switch. It goes where `to` says, `way` UI units along at 1.
#[derive(Component)]
#[require(UiTransform)]
pub struct Cap {
    setting: Setting,
    way: f32,
    to: f32,
    at: f32,
}

/// Something that is lit or not.
#[derive(Component, Clone, Copy)]
pub enum Lit {
    /// Behind a switch, and the lamp beside it.
    On(Setting, Color),
    /// Which of its choices it is on.
    Nth(Setting, usize, Color),
}

impl Lit {
    fn color(self, read: impl Fn(Setting) -> f32) -> Color {
        let (on, c) = match self {
            Lit::On(s, c) => (read(s) > 0.5, c),
            Lit::Nth(s, n, c) => (read(s).round() as usize == n, c),
        };
        if on { c } else { SLOT }
    }
}

/// The light a lamp throws.
#[derive(Component)]
pub struct Halo(Setting, Color);

/// Somewhere to say more about a page, and what it says now: the line at the foot of the panel,
/// or the window so many units high with a picture in it.
#[derive(Component, Default)]
pub struct Memo {
    now: String,
    glass: Option<f32>,
}

/// How far apart a page's rows are, and how high its window is. (Sound has nothing to show.)
fn shares(tab: SettingsTab) -> (f32, Option<f32>) {
    let n = tab.settings().len();
    if matches!(tab, SettingsTab::General | SettingsTab::Hands) {
        return (53.0, None);
    }
    let pitch = match n {
        0..=4 => 53.0,
        5 => 51.0,
        6 => 46.0,
        7 => 42.0,
        _ => 39.0,
    };
    (pitch, Some((PAGE - 8.0 - n as f32 * pitch).clamp(80.0, 136.0)))
}

/// Pages so full that what a name does not say has no room under it: it is said at the foot.
fn is_full(tab: SettingsTab) -> bool {
    tab.settings().len() > 7
}

fn along(s: Setting, v: f32) -> f32 {
    match s.kind() {
        Kind::Slider { min, max, .. } => ((v - min) / (max - min).max(1e-3)).clamp(0.0, 1.0),
        _ => v.clamp(0.0, 1.0),
    }
}

/// How much of the tube shows to the left of the middle of the cap.
fn filled(along: f32) -> f32 {
    (CAP * 0.5 + along * (GROOVE - CAP)) / GROOVE
}

pub fn open(commands: &mut Commands, kit: &Kit, scraps: &Scraps, tab: SettingsTab, save: &MetaSave) {
    commands
        .spawn((
            SettingsRoot,
            super::clicks::Opens,
            overlay_root(),
            BackgroundColor(hex(0x0B0B1E).with_alpha(0.0)),
            Dim(0.76),
            GlobalZIndex(50),
            // Swallow every click that misses the panel's own buttons: the main menu and the
            // pause menu underneath must never see them (a stray click on blank card space
            // used to hit LAUNCH or QUIT).
            bevy::ui::FocusPolicy::Block,
        ))
        .with_children(|p| {
            p.spawn((FitToScreen::Panel, Visibility::Hidden, Node { flex_shrink: 0.0, ..default() })).with_children(|p| {
                p.spawn((
                    kit.slate(Node { width: Val::Px(PANEL.x), height: Val::Px(PANEL.y), padding: UiRect { left: Val::Px(34.0), right: Val::Px(36.0), top: Val::Px(26.0), bottom: Val::Px(24.0) }, align_items: AlignItems::Stretch, flex_shrink: 0.0, ..row(24.0) }),
                    Motion::from(Vec2::new(0.0, 420.0), 0.0),
                ))
                .with_children(|p| {
                    for (i, (x, y)) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
                        const S: f32 = 20.0;
                        p.spawn((
                            Node { position_type: PositionType::Absolute, left: Val::Px(11.0 + x * (PANEL.x - 26.0 - S)), top: Val::Px(10.0 + y * (PANEL.y - 26.0 - S)), width: Val::Px(S), height: Val::Px(S), ..default() },
                            kit.picture(&scraps.screw, Color::WHITE),
                            // (nobody has ever lined these up)
                            UiTransform::from_rotation(Rot2::radians(0.5 + i as f32 * 1.9)),
                        ));
                    }
                    side(p, kit);
                    p.spawn(Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), align_items: AlignItems::Stretch, ..column(12.0) }).with_children(|p| {
                        p.spawn((
                            Page,
                            Node {
                                flex_grow: 1.0,
                                // (as high as there is room for, whatever is on it: DONE stays where it is)
                                flex_basis: Val::Px(0.0),
                                min_height: Val::Px(0.0),
                                padding: UiRect { left: Val::Px(12.0), right: Val::Px(14.0), top: Val::Px(12.0), bottom: Val::Px(10.0) },
                                border: UiRect { left: Val::Px(2.0), right: Val::Px(2.0), top: Val::Px(3.0), bottom: Val::Px(1.0) },
                                border_radius: BorderRadius::all(Val::Px(16.0)),
                                align_items: AlignItems::Stretch,
                                ..column(0.0)
                            },
                            BackgroundColor(hex(0x1A1A3C).with_alpha(0.75)),
                            BorderColor { top: hex(0x0E0E24), left: hex(0x0E0E24), right: hex(0x0E0E24), bottom: CREAM.with_alpha(0.20) },
                        ))
                        .with_children(|p| page(p, kit, tab, save));
                        p.spawn(Node { min_height: Val::Px(46.0), align_items: AlignItems::Center, ..row(14.0) }).with_children(|p| {
                            p.spawn((Memo::default(), Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), align_items: AlignItems::Center, ..row(7.0) }));
                            kit.button(p, Tape::Gold, Some(Act::Back), "DONE", 22.0).insert(SettingsClose);
                        });
                    });
                });
            });
        });
}

/// The way from page to page, and what he thinks of them.
fn side(p: &mut Nest, kit: &Kit) {
    p.spawn(Node { width: Val::Px(SIDE), flex_shrink: 0.0, align_items: AlignItems::FlexStart, ..column(9.0) }).with_children(|p| {
        p.spawn(Node { margin: UiRect { left: Val::Px(-10.0), bottom: Val::Px(14.0), ..default() }, ..default() }).with_children(|p| {
            kit.tape(p, Tape::Gold, "SETTINGS", 27.0, -0.03);
        });
        for t in SettingsTab::ALL {
            for lit in [true, false] {
                kit.button(p, if lit { light(t).0 } else { Tape::Cream }, None, t.label(), 20.0).insert((SettingsTabBtn(t), TabFace { tab: t, lit }));
            }
        }
        p.spawn(Node { align_items: AlignItems::Center, margin: UiRect::top(Val::Px(5.0)), ..row(8.0) }).with_children(|p| {
            kit.key(p, Act::TabRight, 13.0);
            p.spawn(kit.print("next page", 14.0, CREAM.with_alpha(0.8)));
        });
        p.spawn(Node { flex_grow: 1.0, ..default() });
        p.spawn((Aside, Text::new(""), kit.font(&kit.hand, 20.0), TextColor(CREAM.with_alpha(0.84)), LineHeight::RelativeToFont(1.02), Motion::tilted(-0.025), Node { max_width: Val::Px(SIDE), ..default() }));
    });
}

#[derive(Component)]
pub struct Aside;

/// Everything on one page.
pub fn page(p: &mut Nest, kit: &Kit, tab: SettingsTab, save: &MetaSave) {
    p.spawn((kit.print(tab.blurb(), 14.0, CREAM.with_alpha(0.82)), LineHeight::RelativeToFont(1.15), Node { min_height: Val::Px(if is_full(tab) { 18.0 } else { 36.0 }), margin: UiRect { left: Val::Px(10.0), bottom: Val::Px(4.0), ..default() }, ..default() }));
    if tab == SettingsTab::Hands {
        hands::page(p, kit);
    }
    let (pitch, glass) = shares(tab);
    for (i, s) in tab.settings().iter().enumerate() {
        control(p, kit, i, pitch, *s, s.get(save), light(tab).1);
    }
    if let Some(high) = glass {
        p.spawn(Node { flex_grow: 1.0, ..default() });
        p.spawn((
            Memo { glass, ..default() },
            Node { height: Val::Px(high), margin: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), border: UiRect::all(Val::Px(2.0)), border_radius: BorderRadius::all(Val::Px(14.0)), justify_content: JustifyContent::SpaceEvenly, align_items: AlignItems::Center, overflow: Overflow::clip(), flex_shrink: 0.0, ..row(18.0) },
            BackgroundColor(GLASS),
            BorderColor { top: hex(0x090918), left: hex(0x090918), right: hex(0x3C3C6E), bottom: hex(0x4C4C84) },
        ));
    }
}

fn control(p: &mut Nest, kit: &Kit, i: usize, pitch: f32, s: Setting, v: f32, c: Color) {
    let tilt = 0.013 * ((i * 5 + 2) as f32).sin();
    let mut band = p.spawn((Band(i), Spot { sideways: true, pressed: !matches!(s.kind(), Kind::Slider { .. }) }, Node { height: Val::Px(pitch), padding: UiRect::axes(Val::Px(8.0), Val::Px(0.0)), border_radius: BorderRadius::all(Val::Px(12.0)), align_items: AlignItems::Center, flex_shrink: 0.0, ..row(12.0) }, BackgroundColor(Color::NONE)));
    if i == 0 {
        band.insert(First::default());
    }
    band.with_children(|p| {
        p.spawn(Node { width: Val::Px(214.0), flex_shrink: 0.0, align_items: AlignItems::FlexStart, ..column(2.0) }).with_children(|p| {
            p.spawn(row(9.0)).with_children(|p| {
                kit.tape(p, Tape::Cream, s.label(), 15.5, tilt);
                if s == Setting::Fullscreen {
                    kit.key(p, Act::Screen, 13.0);
                }
            });
            if !s.says().is_empty() {
                p.spawn((kit.print(s.says(), 13.0, CREAM.with_alpha(0.82)), TextLayout::new_with_no_wrap(), Node { margin: UiRect::left(Val::Px(5.0)), ..default() }));
            }
        });
        match s.kind() {
            Kind::Slider { .. } => {
                key(p, kit, s, -1.0, "-");
                fader(p, kit, s, pitch - 6.0, v, c);
                key(p, kit, s, 1.0, "+");
                window(p, 92.0, |p| {
                    p.spawn((Readout(s), Text::new(s.display(v)), kit.font(&kit.display, 18.0), TextColor(c), TextLayout::new_with_no_wrap()));
                });
            }
            Kind::Toggle => {
                p.spawn(Node { width: Val::Px(GROOVE + (KEY + 12.0) * 2.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..row(16.0) }).with_children(|p| switch(p, kit, s, v, c));
                window(p, 92.0, |p| {
                    p.spawn((Readout(s), Text::new(s.display(v)), kit.font(&kit.display, 18.0), TextColor(c), TextLayout::new_with_no_wrap()));
                });
            }
            Kind::Choice(n) => {
                key(p, kit, s, -1.0, "←");
                window(p, GROOVE, |p| {
                    p.spawn((Readout(s), Text::new(s.display(v)), kit.font(&kit.display, 17.0), TextColor(c), TextLayout::new_with_no_wrap(), Node { margin: UiRect::bottom(Val::Px(7.0)), ..default() }));
                    p.spawn(Node { position_type: PositionType::Absolute, bottom: Val::Px(3.0), left: Val::Px(0.0), right: Val::Px(0.0), justify_content: JustifyContent::Center, ..row(6.0) }).with_children(|p| {
                        for k in 0..n {
                            let lit = Lit::Nth(s, k, c);
                            p.spawn((lit, Node { width: Val::Px(6.0), height: Val::Px(6.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(lit.color(|_| v))));
                        }
                    });
                });
                key(p, kit, s, 1.0, "→");
            }
        }
    });
}

/// A round key that stands up from the metal.
fn key(p: &mut Nest, kit: &Kit, setting: Setting, dir: f32, glyph: &str) {
    p.spawn((SettingsStep { setting, dir }, Button, Tactile, Node { width: Val::Px(KEY), height: Val::Px(KEY), flex_shrink: 0.0, ..default() })).with_children(|p| {
        p.spawn((
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), border: UiRect { left: Val::Px(2.5), right: Val::Px(2.5), top: Val::Px(2.5), bottom: Val::Px(5.0) }, border_radius: BorderRadius::MAX, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            BackgroundColor(CREAM),
            BorderColor::all(INK),
            Motion::default(),
        ))
        .with_children(|p| {
            p.spawn((Text::new(glyph), kit.font(&kit.display, 18.0), TextColor(INK), TextLayout::new_with_no_wrap()));
        });
    });
}

/// A small dark window with something lit behind it.
fn window(p: &mut Nest, wide: f32, inside: impl FnOnce(&mut Nest)) {
    p.spawn((
        Node { width: Val::Px(wide), height: Val::Px(36.0), border: UiRect::all(Val::Px(2.0)), border_radius: BorderRadius::all(Val::Px(9.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() },
        BackgroundColor(GLASS),
        BorderColor { top: hex(0x090918), left: hex(0x090918), right: hex(0x3C3C6E), bottom: hex(0x4C4C84) },
    ))
    .with_children(|p| inside(p));
}

fn fader(p: &mut Nest, kit: &Kit, s: Setting, high: f32, v: f32, c: Color) {
    let at = along(s, v);
    p.spawn((Groove(s), Interaction::default(), RelativeCursorPosition::default(), Node { width: Val::Px(GROOVE), height: Val::Px(high), flex_shrink: 0.0, ..default() })).with_children(|p| {
        // a mark for every place it stops at
        if let Kind::Slider { min, max, step } = s.kind() {
            let stops = ((max - min) / step).round() as usize;
            p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(CAP * 0.5 - 1.0), right: Val::Px(CAP * 0.5 - 1.0), top: Val::Px(high * 0.5 - 15.0), height: Val::Px(30.0), justify_content: JustifyContent::SpaceBetween, ..row(0.0) }).with_children(|p| {
                for k in 0..=stops {
                    // (longer at the ends and in the middle)
                    let long = k == 0 || k == stops || k * 2 == stops;
                    p.spawn((Node { width: Val::Px(2.0), height: Val::Px(if long { 30.0 } else { 24.0 }), align_self: AlignSelf::Center, ..default() }, BackgroundColor(CREAM.with_alpha(if long { 0.42 } else { 0.24 }))));
                }
            });
        }
        const TUBE: f32 = 13.0;
        kit.meter(p, Node { position_type: PositionType::Absolute, left: Val::Px(0.0), width: Val::Px(GROOVE), top: Val::Px((high - TUBE) * 0.5), ..default() }, TUBE, c, filled(at)).insert(Tube(s));
        const TALL: f32 = 37.0;
        p.spawn((
            Cap { setting: s, way: GROOVE - CAP, to: at, at },
            UiTransform::from_translation(Val2::px(at * (GROOVE - CAP), 0.0)),
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px((high - TALL) * 0.5), width: Val::Px(CAP), height: Val::Px(TALL), border: UiRect { left: Val::Px(3.0), right: Val::Px(3.0), top: Val::Px(3.0), bottom: Val::Px(5.0) }, border_radius: BorderRadius::all(Val::Px(8.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            BackgroundColor(CREAM),
            BorderColor::all(INK),
        ))
        .with_children(|p| {
            p.spawn((Node { width: Val::Px(4.0), height: Val::Px(17.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(INK)));
        });
    });
}

fn switch(p: &mut Nest, kit: &Kit, s: Setting, v: f32, c: Color) {
    const CAP: f32 = 28.0;
    let on = Lit::On(s, c);
    let way = SWITCH.x - 6.0 - CAP - 2.0;
    p.spawn((SettingsStep { setting: s, dir: 1.0 }, Button, Tactile, Node { width: Val::Px(SWITCH.x), height: Val::Px(SWITCH.y), flex_shrink: 0.0, ..default() })).with_children(|p| {
        p.spawn((
            on,
            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), border: UiRect::all(Val::Px(3.0)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, ..default() },
            BackgroundColor(on.color(|_| v)),
            BorderColor::all(hex(0x0E0E24)),
            Motion::default(),
        ))
        .with_children(|p| {
            p.spawn((
                Cap { setting: s, way, to: v, at: v },
                UiTransform::from_translation(Val2::px(v * way, 0.0)),
                Node { width: Val::Px(CAP), height: Val::Px(CAP), margin: UiRect::left(Val::Px(1.0)), border: UiRect { left: Val::Px(3.0), right: Val::Px(3.0), top: Val::Px(3.0), bottom: Val::Px(4.0) }, border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(CREAM),
                BorderColor::all(INK),
            ));
        });
    });
    p.spawn((on, Node { width: Val::Px(17.0), height: Val::Px(17.0), border: UiRect::all(Val::Px(2.0)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() }, BackgroundColor(on.color(|_| v)), BorderColor::all(hex(0x0E0E24)))).with_children(|p| {
        const R: f32 = 27.0;
        let mut halo = kit.picture(&kit.glow, c);
        halo.color.set_alpha(if v > 0.5 { 0.55 } else { 0.0 });
        p.spawn((Halo(s, c), Node { position_type: PositionType::Absolute, left: Val::Px(6.5 - R), top: Val::Px(6.5 - R), width: Val::Px(R * 2.0), height: Val::Px(R * 2.0), ..default() }, halo));
    });
}

/// What there is to say about a page, besides what is on it.
fn memo(tab: SettingsTab, save: &MetaSave, role: NetRole, fit: f32, asking: &Asking, on: Option<usize>) -> String {
    match tab {
        SettingsTab::Hands => asking.said.clone(),
        SettingsTab::Feel => on.and_then(|i| tab.settings().get(i)).map_or(String::new(), |s| s.tells().into()),
        SettingsTab::Display if fit < save.accessibility.ui_scale - 0.004 => format!("This window has room for {:.0}%. The rest comes with a bigger one.", fit * 100.0),
        SettingsTab::Assist if role == NetRole::Client => "In a squad it goes by what the host has set.".into(),
        SettingsTab::Assist if save.assist.is_assisted() => format!("Helping: {}", save.assist.summary()),
        SettingsTab::Assist => "No help switched on. Brave.".into(),
        _ => String::new(),
    }
}

/// What a page changes, changed: nobody should have to go and be hurt to find out what a hurt
/// looks like now.
fn preview(p: &mut Nest, kit: &Kit, tab: SettingsTab, save: &MetaSave, high: f32, words: &str, pad: bool) {
    let a = &save.accessibility;
    let note = |p: &mut Nest, size: f32, color: Color, wide: f32| {
        if !words.is_empty() {
            p.spawn((kit.print(words, size, color), LineHeight::RelativeToFont(1.12), TextLayout::new_with_justify(Justify::Center), Node { max_width: Val::Px(wide), ..default() }));
        }
    };
    match tab {
        SettingsTab::Display => {
            // (the same words and colours as `numbers::style_number`)
            let hits: &[(&str, f32, Color)] = match a.numbers {
                NumberMode::Full => &[("7", 26.0, CREAM), ("48", 28.0, CREAM), ("132!", 40.0, GOLD), ("+5", 26.0, MINT)],
                NumberMode::Merged => &[("55", 29.0, CREAM), ("132!", 40.0, GOLD), ("+5", 26.0, MINT)],
                NumberMode::CritsOnly => &[("132!", 40.0, GOLD)],
                NumberMode::Off => &[],
            };
            p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..row(24.0) }).with_children(|p| {
                for (i, (n, size, c)) in hits.iter().enumerate() {
                    let size = (size * a.number_size).min(76.0) * (high / 128.0).min(1.0);
                    p.spawn((Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, Motion::pop(0.05 * i as f32).leaning(0.05 * ((i * 5) as f32).sin()))).with_children(|p| {
                        if n.ends_with('!') {
                            let r = size * 1.55;
                            p.spawn((Node { position_type: PositionType::Absolute, left: Val::Percent(50.0), top: Val::Percent(50.0), margin: UiRect { left: Val::Px(-r), top: Val::Px(-r), ..default() }, width: Val::Px(r * 2.0), height: Val::Px(r * 2.0), ..default() }, kit.picture(&kit.burst, PINK)));
                        }
                        p.spawn(Sticker::new(*n, size, *c));
                    });
                }
                if hits.is_empty() {
                    p.spawn((Text::new("(quiet)"), kit.font(&kit.hand, 26.0), TextColor(CREAM.with_alpha(0.6))));
                }
            });
            note(p, 14.0, light(tab).1, 250.0);
        }
        SettingsTab::Feel => hands::gate(p, kit, pad, save.hands.southpaw, light(tab).1),
        SettingsTab::Vision => {
            let danger = a.palette.danger();
            // where something is about to land
            p.spawn(Node { width: Val::Px(118.0), height: Val::Px(118.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|p| {
                let (by, hz) = if a.photosensitive { (0.03, 0.5) } else { (0.08, 1.5) };
                for (wide, thick, fill) in [(96.0, 6.0, 0.22), (48.0, 5.0, 0.34)] {
                    let mut e = p.spawn((
                        Node { position_type: PositionType::Absolute, left: Val::Px(59.0 - wide * 0.5), top: Val::Px(59.0 - wide * 0.5), width: Val::Px(wide), height: Val::Px(wide), border: UiRect::all(Val::Px(thick)), border_radius: BorderRadius::MAX, ..default() },
                        BackgroundColor(danger.with_alpha(fill)),
                        BorderColor::all(danger),
                        Motion::default().throbbing(by, hz),
                    ));
                    if a.high_contrast {
                        e.insert(Outline { width: Val::Px(3.0), offset: Val::Px(0.0), color: CREAM });
                    }
                }
            });
            p.spawn(Node { align_items: AlignItems::Center, flex_shrink: 0.0, ..column(8.0) }).with_children(|p| {
                // (as it is on the helmet, `hud.rs`)
                p.spawn(Sticker::new("LOW OXYGEN", 17.0, legible(danger, 4.5)));
                kit.marked_meter(p, Node { width: Val::Px(150.0), ..default() }, 20.0, legible(danger, 4.5), 0.24);
            });
            // the grades, on what they are mostly seen on
            p.spawn((
                kit.paper(Node { flex_wrap: FlexWrap::Wrap, width: Val::Px(262.0), justify_content: JustifyContent::Center, padding: UiRect { left: Val::Px(14.0), right: Val::Px(17.0), top: Val::Px(12.0), bottom: Val::Px(16.0) }, row_gap: Val::Px(9.0), ..row(8.0) }),
                Motion::tilted(0.012),
            ))
            .with_children(|p| swatches(p, kit, a.palette));
        }
        SettingsTab::Assist => {
            // how many of them come, and what a bite costs, and whether there is another go
            let on = &save.assist;
            p.spawn(Node { align_items: AlignItems::FlexStart, flex_shrink: 0.0, ..column(14.0) }).with_children(|p| {
                p.spawn(Node { align_items: AlignItems::FlexEnd, ..row(6.0) }).with_children(|p| {
                    let many = (on.enemy_density * 10.0).round() as usize;
                    for i in 0..10 {
                        critter(p, i, i < many);
                    }
                });
                p.spawn(Node { align_items: AlignItems::Center, ..row(10.0) }).with_children(|p| {
                    let bite = 24.0 * on.enemy_damage;
                    p.spawn((
                        Node { width: Val::Px(214.0), height: Val::Px(20.0), padding: UiRect::all(Val::Px(3.0)), border_radius: BorderRadius::MAX, overflow: Overflow::clip(), ..default() },
                        BackgroundColor(hex(0x2B2B52)),
                    ))
                    .with_children(|p| {
                        p.spawn((Node { width: Val::Percent(100.0 - bite), height: Val::Percent(100.0), border_radius: BorderRadius::left(Val::Px(8.0)), ..default() }, BackgroundColor(MINT)));
                        p.spawn((Node { width: Val::Percent(bite), height: Val::Percent(100.0), margin: UiRect::left(Val::Px(2.0)), border_radius: BorderRadius::right(Val::Px(8.0)), ..default() }, BackgroundColor(a.palette.danger())));
                    });
                    p.spawn((Sticker::new("♥", 26.0, if on.revive_token { PINK } else { hex(0x3A3A66) }), Motion::default().throbbing(if on.revive_token { 0.08 } else { 0.0 }, 1.1)));
                });
            });
            note(p, 17.0, light(tab).1, 260.0);
        }
        _ => note(p, 18.0, light(tab).1, 560.0),
    }
}

/// One of them, or the gap where it would have been.
fn critter(p: &mut Nest, i: usize, comes: bool) {
    let tall = [22.0, 26.0, 20.0, 24.0, 28.0][i % 5];
    p.spawn((
        Node { width: Val::Px(20.0), height: Val::Px(tall), border: UiRect::all(Val::Px(2.0)), border_radius: BorderRadius { top_left: Val::Px(10.0), top_right: Val::Px(10.0), bottom_left: Val::Px(5.0), bottom_right: Val::Px(5.0) }, ..default() },
        BackgroundColor(if comes { hex(0x5B4AA0) } else { Color::NONE }),
        BorderColor::all(if comes { hex(0x8A78D8) } else { hex(0x33335C) }),
        Motion::pop(0.018 * i as f32),
    ))
    .with_children(|p| {
        for x in [2.5, 9.0] {
            if comes {
                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(x), top: Val::Px(5.0), width: Val::Px(4.5), height: Val::Px(6.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(CREAM)));
            }
        }
    });
}

/// The colours the palette remaps, in it. (Danger is beside them, being dangerous.)
fn swatches(p: &mut Nest, kit: &Kit, palette: Palette) {
    for (i, r) in Rarity::LADDER.into_iter().chain([Rarity::Cursed]).enumerate() {
        kit.tape(p, Tape::Of(r.on_paper(palette)), r.name().to_uppercase(), 14.0, 0.02 * ((i * 3 + 4) as f32).sin());
    }
}

/// Keep what is on the panel true to what is set: the only thing that touches it once it is up.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn follow(
    mut commands: Commands,
    kit: Res<Kit>,
    (save, tab, hands, role, finger, asking): (Res<MetaSave>, Res<SettingsTab>, Res<Hands>, Res<NetRole>, Res<Finger>, Res<Asking>),
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    (pads, bands): (Query<(), With<Gamepad>>, Query<(Entity, &Interaction, &Band)>),
    mut texts: Query<(&mut Text, Option<&Readout>), Or<(With<Readout>, With<Aside>)>>,
    mut tubes: Query<(&Tube, &mut Meter)>,
    mut caps: Query<&mut Cap>,
    mut lights: Query<(Entity, &mut BackgroundColor, Option<&Lit>), Or<(With<Lit>, With<Band>)>>,
    mut halos: Query<(&Halo, &mut ImageNode)>,
    mut faces: Query<(&TabFace, &mut Node)>,
    mut memos: Query<(Entity, &mut Memo)>,
) {
    let read = |s: Setting| hands.reads(s, &save);
    for (mut t, r) in &mut texts {
        match r {
            Some(r) => say(&mut t, r.0.display(read(r.0))),
            None => say(&mut t, aside(*tab)),
        }
    }
    for (s, mut m) in &mut tubes {
        let to = filled(along(s.0, read(s.0)));
        if m.to != to {
            m.to = to;
        }
    }
    for mut c in &mut caps {
        let to = along(c.setting, read(c.setting));
        if c.to != to {
            c.to = to;
        }
    }
    for (e, mut c, lit) in &mut lights {
        let want = match lit {
            Some(l) => l.color(read),
            None if finger.on() == Some(e) => CREAM.with_alpha(0.13),
            None => Color::NONE,
        };
        c.set_if_neq(BackgroundColor(want));
    }
    for (h, mut img) in &mut halos {
        let want = h.1.with_alpha(if read(h.0) > 0.5 { 0.55 } else { 0.0 });
        if img.color != want {
            img.color = want;
        }
    }
    for (f, mut n) in &mut faces {
        let d = if (f.tab == *tab) == f.lit { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
    // (which row he is on, with whatever he points)
    let on = bands.iter().find(|(e, i, _)| finger.on() == Some(*e) || **i != Interaction::None).map(|(.., b)| b.0);
    for (e, mut m) in &mut memos {
        let a = &save.accessibility;
        let mut words = memo(*tab, &save, *role, effective_ui_scale(a.ui_scale, windows.iter().next()), &asking, on);
        let pad = *tab == SettingsTab::Feel && !pads.is_empty();
        if (m.glass.is_none() && shares(*tab).1.is_some()) != is_full(*tab) {
            // (it is said in the window; or the window is for a picture, and it is said at the foot)
            words.clear();
        }
        // everything a picture could be of; and it has to have been drawn once
        let now = if m.glass.is_some() { format!("{:?} {words} {:?} {} {} {} {} {:?} {pad} {}", *tab, a.palette, a.high_contrast, a.photosensitive, a.numbers.name(), a.number_size, save.assist, save.hands.southpaw) } else { format!("{words}.") };
        if m.now != now {
            m.now = now;
            let glass = m.glass;
            commands.entity(e).despawn_related::<Children>().with_children(|p| {
                if let Some(high) = glass {
                    preview(p, &kit, *tab, &save, high, &words, pad);
                } else {
                    p.spawn((kit.print(words, 15.0, CREAM), LineHeight::RelativeToFont(1.1)));
                }
            });
        }
    }
}

pub fn slide(time: Res<Time<Real>>, mut q: Query<(&mut Cap, &mut UiTransform)>) {
    let k = 1.0 - (-26.0 * time.delta_secs().min(0.05)).exp();
    for (mut c, mut tf) in &mut q {
        if c.at == c.to {
            continue;
        }
        let c = c.bypass_change_detection();
        c.at += (c.to - c.at) * k;
        if (c.to - c.at).abs() * c.way < 0.25 {
            c.at = c.to;
        }
        tf.translation = Val2::px(c.at * c.way, 0.0);
    }
}
