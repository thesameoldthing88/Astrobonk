//! THE HUD: what Milo can read from inside the helmet without looking away from the planet.
//!
//! Everything hugs an edge; the middle belongs to the world. Round the glass:
//!
//! * top, middle: the CLOCK, the world's name, and a signal meter that dies with the time left.
//!   Under it whoever is trying to kill you, and the radio (`radio.rs`);
//! * top right: the TALLY. Bonks, gold, silver;
//! * bottom left: MILO. His face, his oxygen in its tube, his shield as a second glass over it,
//!   and what is going right or wrong with him (`chips.rs`);
//! * bottom right: the TRAY (`tray.rs`), what he is carrying;
//! * along the bottom edge: XP, with the level on a patch in the middle, and over that what
//!   `E` would do here;
//! * round the rim: the MARKERS (`markers.rs`), what is over the horizon.
//!
//! None of it simulates anything, and none of it writes a value that has not changed.

use super::caps::{Does, Piece};
use super::kit::{hex, legible, liquid, row, set, Entrance, Feel, Kit, Meter, Motion, Nest, Rolling, Sticker, Tape, CREAM, GOLD, INK, MINT, PINK, SKY};
use super::patches::{Patch, Sign};
use super::visor::Visor;
use super::{chips, kit, markers, tray, Taken};
use crate::config::{HURT_TINT_PEAK, HURT_TINT_PEAK_REDUCED, HURT_TINT_SECS};
use crate::content::journey;
use crate::enemies::{Boss, Enemy};
use crate::interact::InteractPrompt;
use crate::milo::Face;
use crate::net::PlayerVitals;
use crate::player::{LocalPlayer, Player, PlayerRig};
use crate::run::{xp_needed, PlayerState, RunPhase, RunState};
use crate::save::MetaSave;
use bevy::prelude::*;

pub use super::radio::BannerQueue;

/// How far in from the glass anything sits, UI units.
pub const RIM: f32 = 14.0;

#[derive(Component)]
pub struct HudRoot;

/// Steps aside while a panel is up: it sits where the cards go.
#[derive(Component)]
pub struct MidHud;

/// Along the bottom (Milo, the level, the tray): steps aside only when there is not room for a
/// panel as well.
#[derive(Component)]
pub struct LowHud;

/// The corner the tallies are kept in.
#[derive(Component)]
pub struct Purse;

/// Which words these are.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    Clock,
    Oxygen,
    Shield,
    Level,
}

/// The second and third copies of the time, that come loose when the signal goes.
#[derive(Component)]
pub struct ClockGhost(f32);
#[derive(Component)]
pub struct SignalBar(usize);
#[derive(Component)]
pub struct WorldTag;
#[derive(Component)]
pub struct WorldName;

#[derive(Component)]
pub struct BossBar;
#[derive(Component)]
pub struct BossTube;
#[derive(Component)]
pub struct BossPatch;
/// A line on its bar: one of its fights ends there and the next begins (`bosses::marks`).
#[derive(Component)]
pub struct FightMark(usize);
/// As many as anybody has.
const MARKS: usize = 3;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Tally {
    Bonks,
    Gold,
    Silver,
}

#[derive(Component)]
pub struct Portrait;
#[derive(Component)]
pub struct Oxygen;
#[derive(Component)]
pub struct Glass;
#[derive(Component)]
pub struct XpTube;
#[derive(Component)]
pub struct LevelPatch;
#[derive(Component)]
pub struct LevelHud;
/// Danger, at the edges of the glass.
#[derive(Component)]
pub struct Wash;
/// What The Static looks like through a visor.
#[derive(Component)]
pub struct Snow;
/// Who the boss bar is about.
#[derive(Component)]
pub struct BossName;
#[derive(Component)]
pub struct DustOverlay;
#[derive(Component)]
pub struct PromptBox;
/// ...and how long he has had his finger on it, for what wants to be held (`door::Thumb`).
#[derive(Component)]
pub struct Held;
/// The part of all this that is there where nobody fights as well: what E does. (The camp and
/// Home have no clock, no oxygen and no bag; they have things one can walk up to.)
#[derive(Component)]
pub struct Always;

/// The boss's plate, where there is room for all of it.
const BOSS_W: f32 = 500.0;
const TUBE_W: f32 = 262.0;
const TUBE_H: f32 = 30.0;
const HEAD: f32 = 108.0;
/// Where his oxygen starts: at his cheek, so that none of it is hidden behind his head.
const CHEEK: f32 = HEAD - 17.0;
const STEELY: Color = hex(0xDCE4F6);

/// What happens to the glass itself, dust and hurt and snow: behind the damage numbers (-1)
/// and every instrument, whichever root they hang from.
pub const ON_THE_GLASS: GlobalZIndex = GlobalZIndex(-2);

fn whole_screen() -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }
}

/// A row across the screen that holds one thing in its middle.
pub fn across(at: Node) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(0.0), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..at }
}

pub fn spawn_hud(mut commands: Commands, kit: Res<Kit>, run: Res<RunState>, q_ps: Query<&PlayerState, With<LocalPlayer>>) {
    let kit = &*kit;
    let suit = q_ps.iter().next().map(|p| p.character).unwrap_or(run.character);
    commands.spawn((HudRoot, whole_screen(), Pickable::IGNORE)).with_children(|root| {
        root.spawn((DustOverlay, whole_screen(), kit.picture(&kit.edges, Color::NONE), BackgroundColor(Color::NONE), ON_THE_GLASS, Pickable::IGNORE));
        root.spawn((Wash, whole_screen(), kit.picture(&kit.edges, Color::NONE), ON_THE_GLASS, Pickable::IGNORE));
        root.spawn((Snow, whole_screen(), kit.picture(&kit.snow[0], Color::NONE), Visibility::Hidden, ON_THE_GLASS, Pickable::IGNORE));
        markers::spawn(root, kit);
        clock(root, kit);
        boss_bar(root, kit);
        tally(root, kit);
        milo(root, kit, suit);
        chips::spawn(root, kit);
        tray::spawn(root);
        level(root, kit);
    });
    commands.spawn((Always, whole_screen(), Pickable::IGNORE)).with_child((PromptBox, MidHud, across(Node { bottom: Val::Px(88.0), ..default() })));
}

pub fn despawn_hud(mut commands: Commands, q: Query<Entity, Or<(With<HudRoot>, With<Always>)>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

/// All of this is painted on the inside of a helmet. Whoever is watching puts it on as the
/// lights go up on a run, and when the run is over the camera leaves him, and leaves it where it
/// was: the instruments go past on both sides, and the last picture has nothing written on it.
/// Where nobody fights he has no use for instruments, and there are none.
#[allow(clippy::type_complexity)]
pub fn helmet(
    time: Res<Time<Real>>,
    (phase, run, over): (Res<RunPhase>, Res<RunState>, Option<Res<State<crate::camp::page::Over>>>),
    feel: Res<Feel>,
    (curtain, down): (Option<Res<crate::curtain::Curtain>>, Option<Res<crate::title::Flight>>),
    fresh: Query<(), Added<HudRoot>>,
    mut roots: Query<(&mut UiTransform, &mut Visibility, Has<Always>), Or<(With<HudRoot>, With<super::coop_hud::CoopHudRoot>, With<Always>)>>,
    mut worn: Local<(f32, f32)>,
) {
    /// So much bigger, and everything that hugs an edge is off it.
    const AWAY: f32 = 0.95;
    /// The lights stay on him for a moment and then go up as far as the edges, so there is nothing
    /// to see of it before this. And his oxygen has to be seen to be gone before anybody lets go
    /// of him (`farewell.rs`: he has been struck, and the camera has yet to leave the ground).
    const ON: (f32, f32) = (0.76, 0.42);
    const OFF: (f32, f32) = (0.50, 0.40);
    let (on, off) = &mut *worn;
    let dt = time.delta_secs().min(feel.step);
    if !fresh.is_empty() {
        (*on, *off) = (0.0, 0.0);
    }
    if !curtain.is_some_and(|c| c.is_dark()) && down.is_none_or(|f| f.is_over()) {
        *on += dt;
    }
    *off = if *phase == RunPhase::Dead { *off + dt } else { 0.0 };
    let part = |t: f32, (after, long): (f32, f32)| ((t - after) / long).clamp(0.0, 1.0);
    let gone = part(*off, OFF);
    let size = if feel.shake <= 0.01 { 1.0 } else { 1.0 + AWAY * (1.0 - kit::overshoot(part(*on, ON), 0.9)) + AWAY * gone * gone };
    // (nor on a page that is laid over the camp)
    let page = over.is_some_and(|o| *o.get() != crate::camp::page::Over::Nothing);
    for (mut tf, mut v, always) in &mut roots {
        if tf.scale != Vec2::splat(size) {
            tf.scale = Vec2::splat(size);
        }
        let away = gone >= 1.0 || (run.nobody_fights() && !always) || page;
        v.set_if_neq(if away { Visibility::Hidden } else { Visibility::Inherited });
    }
}

fn clock(root: &mut Nest, kit: &Kit) {
    root.spawn(across(Node { top: Val::Px(2.0), ..default() })).with_children(|c| {
        c.spawn((Taken, Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() })).with_children(|c| {
            c.spawn((Node::default(), Motion::default())).with_children(|d| {
                for (way, color) in [(-1.0, MINT), (1.0, PINK)] {
                    d.spawn((
                        ClockGhost(way),
                        Text::new("0:00"),
                        kit.font(&kit.display_ink, 46.0),
                        TextColor(color),
                        TextLayout::new_with_no_wrap(),
                        Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), ..default() },
                        Motion::default(),
                        Visibility::Hidden,
                    ));
                }
                d.spawn((Says::Clock, Sticker::new("0:00", 46.0, CREAM), Motion::default()));
            });
            c.spawn(Node { margin: UiRect::top(Val::Px(-9.0)), ..row(4.0) }).with_children(|c| {
                c.spawn((
                    Node { height: Val::Px(17.0), padding: UiRect { left: Val::Px(5.0), right: Val::Px(5.0), top: Val::Px(3.0), bottom: Val::Px(3.0) }, border_radius: BorderRadius::all(Val::Px(5.0)), align_items: AlignItems::FlexEnd, column_gap: Val::Px(2.0), ..default() },
                    BackgroundColor(INK),
                ))
                .with_children(|m| {
                    for i in 0..5 {
                        m.spawn((SignalBar(i), Node { width: Val::Px(3.5), height: Val::Px(3.0 + 2.0 * i as f32), border_radius: BorderRadius::all(Val::Px(1.0)), ..default() }, BackgroundColor(MINT)));
                    }
                });
                c.spawn((
                    WorldTag,
                    Node { padding: UiRect { left: Val::Px(8.0), right: Val::Px(8.0), top: Val::Px(2.0), bottom: Val::Px(3.0) }, ..row(0.0) },
                    kit.strip(Tape::Ink),
                    Motion::tilted(-0.018),
                ))
                .with_children(|t| {
                    t.spawn((WorldName, kit.punched(Tape::Ink, "", 13.0)));
                });
            });
        });
    });
}

fn boss_bar(root: &mut Nest, kit: &Kit) {
    root.spawn((BossBar, across(Node { top: Val::Px(70.0), ..default() }), Visibility::Hidden)).with_children(|c| {
        c.spawn((Node { width: Val::Px(BOSS_W), height: Val::Px(46.0), ..default() }, Motion::default(), BossPatch, Taken)).with_children(|c| {
            kit.meter(c, Node { position_type: PositionType::Absolute, left: Val::Px(24.0), right: Val::Px(0.0), bottom: Val::Px(1.0), ..default() }, 24.0, GOLD, 1.0)
                .insert(BossTube)
                .with_children(|t| {
                    // where it changes its mind about you (`update_boss_bar` puts them where
                    // this one does)
                    for i in 0..MARKS {
                        t.spawn((FightMark(i), Node { position_type: PositionType::Absolute, top: Val::Px(0.0), bottom: Val::Px(0.0), width: Val::Px(3.0), display: Display::None, ..default() }, BackgroundColor(INK.with_alpha(0.8))));
                    }
                });
            c.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(-2.0), ..default() },)).with_children(|c| {
                c.spawn(kit.patch(Patch::Sign(Sign::Boss), 50.0));
            });
            // the plate, screwed on a little crooked
            c.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(56.0), top: Val::Px(-5.0), padding: UiRect { left: Val::Px(10.0), right: Val::Px(11.0), top: Val::Px(2.0), bottom: Val::Px(4.0) }, ..default() },
                kit.strip(Tape::Ink),
                Motion::tilted(-0.01),
            ))
            .with_children(|c| {
                c.spawn((BossName, kit.punched(Tape::Ink, "", 18.0)));
            });
        });
    });
}

fn tally(root: &mut Nest, kit: &Kit) {
    root.spawn((Purse, Taken, Node { position_type: PositionType::Absolute, top: Val::Px(10.0), right: Val::Px(RIM), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: Val::Px(1.0), column_gap: Val::Px(12.0), ..default() })).with_children(|c| {
        let mut line = |which: Tally, sign: Sign, patch: f32, size: f32, color: Color, write: fn(i64) -> String| {
            c.spawn(row(8.0)).with_children(|c| {
                c.spawn((which, Sticker::new(write(0), size, color), Rolling::new(0.0, write), Motion::default()));
                c.spawn(Node { width: Val::Px(42.0), justify_content: JustifyContent::Center, ..default() }).with_children(|c| {
                    c.spawn(kit.patch(Patch::Sign(sign), patch));
                });
            });
        };
        line(Tally::Bonks, Sign::Bonk, 42.0, 30.0, CREAM, kit::commas);
        line(Tally::Gold, Sign::Gold, 31.0, 22.0, GOLD, kit::commas);
        line(Tally::Silver, Sign::Silver, 31.0, 22.0, STEELY, kit::commas);
        chips::spawn_assist(c);
    });
}

fn milo(root: &mut Nest, kit: &Kit, suit: crate::content::characters::SuitKind) {
    root.spawn((LowHud, Taken, Node { position_type: PositionType::Absolute, left: Val::Px(6.0), bottom: Val::Px(16.0), width: Val::Px(HEAD + TUBE_W), height: Val::Px(HEAD), ..default() })).with_children(|c| {
        // the shield is a second tube of glass round the first
        c.spawn((
            Glass,
            Node { position_type: PositionType::Absolute, left: Val::Px(CHEEK - 7.0), bottom: Val::Px(8.0), width: Val::Px(0.0), height: Val::Px(TUBE_H + 14.0), border: UiRect::all(Val::Px(3.0)), border_radius: BorderRadius::MAX, ..default() },
            BackgroundColor(hex(0xBFE9FF).with_alpha(0.55)),
            BorderColor::all(INK),
            Visibility::Hidden,
            Motion::default(),
        ))
        .with_children(|g| {
            // the light in it, a hair inside the ink
            g.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(0.0), bottom: Val::Px(0.0), border: UiRect::all(Val::Px(3.0)), border_radius: BorderRadius::MAX, ..default() },
                BorderColor::all(hex(0xE9FAFF)),
            ));
        });
        kit.marked_meter(c, Node { position_type: PositionType::Absolute, left: Val::Px(CHEEK), bottom: Val::Px(15.0), width: Val::Px(TUBE_W), ..default() }, TUBE_H, SKY, 1.0).insert((Oxygen, Motion::default()));
        c.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(HEAD + 12.0), bottom: Val::Px(17.0), align_items: AlignItems::FlexEnd, column_gap: Val::Px(7.0), ..default() }).with_children(|c| {
            c.spawn((Says::Oxygen, Sticker::new("100", 22.0, CREAM), Motion::default()));
            c.spawn((Says::Shield, Sticker::new("", 18.0, hex(0xD6F3FF)), Motion::default()));
        });
        c.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(HEAD + 2.0), bottom: Val::Px(TUBE_H + 21.0), ..default() }).with_children(|c| {
            kit.tape(c, Tape::Ink, "OXYGEN", 13.0, -0.03);
        });
        c.spawn((Portrait, Visor::new(suit, HEAD), Node { position_type: PositionType::Absolute, left: Val::Px(0.0), bottom: Val::Px(0.0), ..default() }));
    });
}

fn level(root: &mut Nest, kit: &Kit) {
    // wider than the screen, so its round ends are out of sight and it reads as a line of light
    kit.lit_meter(root, Node { position_type: PositionType::Absolute, left: Val::Px(-12.0), right: Val::Px(-12.0), bottom: Val::Px(-4.0), ..default() }, 15.0, MINT, 0.0).insert(XpTube);
    root.spawn((LowHud, LevelHud, across(Node { bottom: Val::Px(2.0), ..default() }))).with_children(|c| {
        c.spawn((LevelPatch, Node { width: Val::Px(62.0), height: Val::Px(62.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, Motion::default())).with_children(|c| {
            c.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(7.0), right: Val::Px(7.0), top: Val::Px(7.0), bottom: Val::Px(7.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(hex(0x2C2C5C))));
            let (mut n, mut hoop) = kit.patch(Patch::Sign(Sign::Hoop), 62.0);
            n.position_type = PositionType::Absolute;
            hoop.color = GOLD;
            c.spawn((n, hoop));
            c.spawn((Node { position_type: PositionType::Absolute, top: Val::Px(10.0), ..default() }, kit.punched(Tape::Ink, "LV", 13.0)));
            c.spawn((Says::Level, Sticker::new("1", 22.0, CREAM), Node { margin: UiRect::top(Val::Px(8.0)), ..default() }));
        });
    });
}

// ------------------------------------------------------------------ the clock

/// What the time is doing to him.
#[derive(Clone, Copy, PartialEq)]
enum Hour {
    Fine,
    /// The last minute.
    Late,
    Static,
}

fn m_ss(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The clock, the signal, and the world's name. All is well until the last minute; then the
/// digits go the colour of danger, swell, and knock on the glass once a second. Under The
/// Static the name of the place goes too, and the time comes apart.
#[allow(clippy::type_complexity)]
pub fn update_clock(
    run: Res<RunState>,
    time: Res<Time<Real>>,
    (save, feel, kit): (Res<MetaSave>, Res<Feel>, Res<Kit>),
    mut digits: Query<(&Says, &mut Sticker, &mut Motion), Without<ClockGhost>>,
    mut ghosts: Query<(&ClockGhost, &mut Text, &mut Motion, &mut Visibility)>,
    mut bars: Query<(&SignalBar, &mut BackgroundColor)>,
    mut tag: Query<(&mut ImageNode, &mut Motion), (With<WorldTag>, Without<ClockGhost>, Without<Says>)>,
    mut name: Query<&mut Text, (With<WorldName>, Without<ClockGhost>)>,
    mut last_tick: Local<u32>,
) {
    let danger = save.accessibility.palette.danger();
    let t = time.elapsed_secs();
    let left = if run.static_active { run.static_timer } else { run.timer };
    let hour = match () {
        _ if run.static_active => Hour::Static,
        _ if run.timer < 60.0 => Hour::Late,
        _ => Hour::Fine,
    };
    let text = m_ss(left);
    for (says, mut s, mut m) in &mut digits {
        if *says != Says::Clock {
            continue;
        }
        Sticker::say(&mut s, &text);
        Sticker::paint(&mut s, if hour == Hour::Fine { CREAM } else { legible(danger.mix(&CREAM, 0.16), 5.0) });
        let tick = left as u32;
        let m = m.bypass_change_detection();
        let near = 1.0 - (run.timer / 60.0).clamp(0.0, 1.0);
        match hour {
            Hour::Fine => (m.size, m.shiver) = (1.0, 0.0),
            Hour::Late => {
                // grows as it runs out, and knocks on every second
                m.size = 1.0 + 0.16 * near;
                m.shiver = 1.6 * ((near - 0.75) * 4.0).max(0.0);
                if tick != *last_tick {
                    m.punch(0.35 + 0.55 * near);
                }
            }
            Hour::Static => (m.size, m.shiver) = (1.12, 2.2),
        }
        *last_tick = tick;
    }
    // the copies: loose all the time once The Static is here, slipping now and then before
    let slipping = hour == Hour::Static || (hour == Hour::Late && run.timer < 20.0 && (t * 1.3).fract() < 0.12);
    let show = slipping && feel.flash;
    for (g, mut text_g, mut m, mut vis) in &mut ghosts {
        vis.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
        if show {
            kit::say(&mut text_g, &text);
            let m = m.bypass_change_detection();
            m.size = 1.12;
            m.shiver = 3.0;
            m.nudge = Vec2::new(g.0 * (4.0 + 2.5 * (t * 2.1).sin()), g.0 * 1.5 * (t * 3.3).cos());
        }
    }
    // the signal home: it goes as the time goes, and at the end it cannot make up its mind
    let whole = journey::clock(run.stage);
    let mut signal = ((run.timer / whole).clamp(0.0, 1.0) * 5.0).ceil() as usize;
    if hour == Hour::Late {
        signal = if feel.flash && (t * 2.2).sin() < -0.2 { 0 } else { 1 };
    }
    let on = if hour == Hour::Static { 0 } else { signal };
    for (bar, mut bg) in &mut bars {
        let c = match () {
            _ if bar.0 < on && hour == Hour::Late => legible(danger, 3.0),
            _ if bar.0 < on => MINT,
            _ => hex(0x5A5A86),
        };
        set(&mut bg, BackgroundColor(c));
    }
    let (words, tape) = if hour == Hour::Static { ("THE STATIC", Tape::Of(danger)) } else { (run.planet().def().name, Tape::Ink) };
    if let Ok(mut n) = name.single_mut() {
        kit::say(&mut n, words);
    }
    if let Ok((mut img, mut m)) = tag.single_mut() {
        let c = kit.strip(tape).color;
        if img.color != c {
            img.color = c;
        }
        m.bypass_change_detection().shiver = if hour == Hour::Static { 1.2 } else { 0.0 };
    }
}

/// The picture breaks up at the edges while The Static is here, and is worse when it has him.
/// Two still pictures of noise, swapped and turned over; where nothing may flash, only one.
pub fn update_snow(time: Res<Time<Real>>, run: Res<RunState>, (kit, feel): (Res<Kit>, Res<Feel>), q_ps: Query<&PlayerState, With<LocalPlayer>>, mut q: Query<(&mut ImageNode, &mut Visibility), With<Snow>>, mut last: Local<u32>) {
    let Ok((mut img, mut vis)) = q.single_mut() else { return };
    let much = match q_ps.single() {
        Ok(ps) if ps.claimed => 0.6,
        Ok(ps) if ps.dead => 0.4 * ps.static_meter,
        _ if run.static_active => 0.14,
        _ => 0.0,
    };
    vis.set_if_neq(if much > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    if much <= 0.0 {
        return;
    }
    let c = Color::WHITE.with_alpha((much * 100.0).round() / 100.0);
    if img.color != c {
        img.color = c;
    }
    let n = (time.elapsed_secs() * 14.0) as u32;
    if feel.flash && n != *last {
        *last = n;
        // eight ways to look at it, never the same one twice running
        let way = n.wrapping_mul(5) % 8;
        img.image = kit.snow[(way & 1) as usize].clone();
        (img.flip_x, img.flip_y) = (way & 2 != 0, way & 4 != 0);
    }
}

// ------------------------------------------------------------------ the tally

pub fn update_tally(run: Res<RunState>, q_ps: Query<&PlayerState, With<LocalPlayer>>, mut q: Query<(&Tally, &mut Rolling)>) {
    let Ok(ps) = q_ps.single() else { return };
    for (which, mut r) in &mut q {
        let v = match which {
            Tally::Bonks => run.kills as f64,
            Tally::Gold => ps.gold as f64,
            Tally::Silver => run.silver_run as f64,
        };
        if r.to != v {
            r.to = v;
        }
    }
}

// ------------------------------------------------------------------ Milo

/// How he has been doing, as far as this machine can see.
#[derive(Default)]
pub struct Pulse {
    /// The HUD these are the numbers of: a fresh one starts from its own.
    of: Option<Entity>,
    pool: f32,
    level: u32,
    hurt: f32,
    /// How much of him the blow took that he is still feeling (`sting`).
    sting: f32,
    glee: f32,
    shot: f32,
    still: f32,
    /// The first weapon's cooldown last frame: it going up is a shot.
    cd: f32,
    shade: u32,
}

/// Lub-dub.
fn heartbeat(t: f32) -> f32 {
    let u = t.fract();
    let bump = |at: f32, w: f32| (1.0 - ((u - at) / w).abs()).max(0.0);
    (bump(0.12, 0.12) + 0.65 * bump(0.38, 0.14)).min(1.0)
}

/// How red a blow turns the edges of the glass, by the share it took of what he had left: a
/// bite is a breath of it, and he is bitten twice a second in a crowd; a quarter of him is all
/// of it. (So the same bite reads louder and louder on the way down.)
fn sting(took: f32, had: f32) -> f32 {
    0.15 + 0.85 * (took / had.max(1.0) / 0.25).clamp(0.0, 1.0)
}

/// The face for this moment: the same reading of him that `milo::Milo::face` makes.
fn face(ps: &PlayerState, sliding: bool, low: f32, p: &Pulse) -> Face {
    match () {
        _ if ps.dead => Face::Out,
        _ if p.hurt > 0.0 => Face::Hurt,
        _ if p.glee > 0.0 => Face::Glee,
        _ if low > 0.6 => Face::Fear,
        _ if sliding => Face::Glee,
        _ if p.shot > 0.0 => Face::Grit,
        _ if p.still > 11.0 => Face::Sleepy,
        _ => Face::Open,
    }
}

/// Milo, his oxygen, his shield, his level. Running out of oxygen is something you should
/// feel before you read it: the tube turns the colour of danger, beats like a heart and
/// shakes, his eyes go wide, and the dark closes in from the edges.
#[allow(clippy::type_complexity)]
pub fn update_vitals(
    time: Res<Time<Real>>,
    (save, feel): (Res<MetaSave>, Res<Feel>),
    hud: Query<Entity, With<HudRoot>>,
    q_me: Query<(&PlayerState, &Player, Option<&crate::techs::MoveTech>), With<LocalPlayer>>,
    cam: Query<&GlobalTransform, With<PlayerRig>>,
    mut p: Local<Pulse>,
    mut head: Query<(&mut Visor, &mut Motion), With<Portrait>>,
    mut words: Query<(&Says, &mut Sticker, Option<&mut Motion>), (Without<Portrait>, Without<ClockGhost>)>,
    mut oxygen: Query<(&mut Meter, &mut Motion), (With<Oxygen>, Without<Portrait>, Without<Says>, Without<XpTube>)>,
    mut glass: Query<(&mut Node, &mut Visibility), With<Glass>>,
    mut xp: Query<&mut Meter, (With<XpTube>, Without<Oxygen>)>,
    mut patch: Query<&mut Motion, (With<LevelPatch>, Without<Oxygen>, Without<Portrait>, Without<Says>)>,
    mut liquids: Query<(&mut BackgroundColor, &mut BackgroundGradient)>,
    mut wash: Query<&mut ImageNode, With<Wash>>,
) {
    let (Ok((ps, body, tech)), Ok(hud)) = (q_me.single(), hud.single()) else { return };
    let p = &mut *p;
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let max = ps.stats.max_hp.max(1.0);
    let frac = (ps.hp / max).clamp(0.0, 1.0);
    let low = if ps.dead { 0.0 } else { ((0.45 - frac) / 0.23).clamp(0.0, 1.0) };
    let danger = save.accessibility.palette.danger();

    // what just happened to him
    let pool = ps.hp.max(0.0) + ps.shield.max(0.0);
    let cd = ps.weapons.first().map_or(0.0, |w| w.cd);
    if p.of != Some(hud) {
        *p = Pulse { of: Some(hud), pool, level: ps.level, cd, shade: u32::MAX, ..default() };
    }
    // The tint marks what a hit TOOK, HP or shield, seen on the HUD's own machine: a joiner
    // gets it from the vitals the host streams, and a revive (HP going up) never tints.
    let struck = pool < p.pool - 0.01;
    if struck {
        // (a bite does not wipe out the blow before it)
        p.sting = sting(p.pool - pool, p.pool).max(p.sting * p.hurt / HURT_TINT_SECS);
        p.hurt = HURT_TINT_SECS;
    }
    let levelled = ps.level > p.level;
    if levelled {
        p.glee = 1.4;
    }
    if cd > p.cd + 0.01 {
        p.shot = 0.9;
    }
    (p.pool, p.level, p.cd) = (pool, ps.level, cd);
    let speed = body.vel_t.length();
    p.still = if speed < 0.5 && !struck { p.still + dt } else { 0.0 };
    for v in [&mut p.hurt, &mut p.glee, &mut p.shot] {
        *v = (*v - dt).max(0.0);
    }

    // his face
    if let Ok((mut v, mut m)) = head.single_mut() {
        let sliding = body.slide_timer > 0.0 || tech.is_some_and(|t| t.grind.is_some());
        let v = v.bypass_change_detection();
        v.suit = ps.character;
        v.face = face(ps, sliding, low, p);
        v.gaze = match cam.single() {
            Ok(c) if speed > 1.0 => {
                let way = body.vel_t / speed;
                Vec2::new(way.dot(*c.right()), -way.dot(*c.up())) * 0.9
            }
            _ => Vec2::ZERO,
        };
        let m = m.bypass_change_detection();
        if struck {
            m.punch(0.5);
        }
        if levelled {
            m.punch(1.0);
        }
        m.shiver = if p.hurt > 0.0 { 5.0 } else { 2.6 * low };
        m.tilt = if ps.dead { 0.32 } else { 0.05 * (t * 0.8).sin() + (v.gaze.x * 0.06) };
    }

    // his oxygen
    let beat = 1.15 + 0.9 * low;
    if let Ok((mut tube, mut m)) = oxygen.single_mut() {
        if tube.to != frac {
            tube.to = frac;
        }
        let m = m.bypass_change_detection();
        m.shiver = 1.8 * (low - 0.35).max(0.0);
        m.throb = if low > 0.05 { (0.035 * low, beat) } else { (0.0, 0.0) };
        if struck {
            m.punch(0.25);
        }
        let shade = (low * 12.0).round() as u32;
        if p.shade != shade {
            if let Ok((mut bg, mut body)) = liquids.get_mut(tube.fill()) {
                p.shade = shade;
                // (against the tube, which is lighter than ink)
                let c = SKY.mix(&legible(danger, 4.5), (shade as f32 / 12.0 * 2.0).min(1.0));
                (bg.0, *body) = (c, liquid(c));
            }
        }
    }
    for (says, mut s, m) in &mut words {
        match says {
            Says::Oxygen => {
                // (never none while he stands, and never more than there is)
                let full = max.round();
                Sticker::say(&mut s, format!("{:.0}/{full:.0}", ps.hp.max(0.0).ceil().min(full)));
            }
            Says::Shield => {
                Sticker::say(&mut s, if ps.shield >= 0.5 { format!("+{:.0}", ps.shield) } else { String::new() });
            }
            Says::Level => {
                if Sticker::say(&mut s, ps.level.to_string()) && ps.level > 99 {
                    s.size = 18.0;
                }
            }
            _ => continue,
        }
        if let (true, Says::Oxygen, Some(mut m)) = (struck, says, m) {
            m.bypass_change_detection().punch(0.6);
        }
    }

    // the second glass
    if let Ok((mut n, mut vis)) = glass.single_mut() {
        let k = (ps.shield / ps.stats.shield.max(ps.shield).max(1.0)).clamp(0.0, 1.0);
        let w = Val::Px((TUBE_H + (TUBE_W + 14.0 - TUBE_H) * k).round());
        if n.width != w {
            n.width = w;
        }
        vis.set_if_neq(if ps.shield >= 0.5 { Visibility::Inherited } else { Visibility::Hidden });
    }

    // how much he has learned
    if let Ok(mut tube) = xp.single_mut() {
        let to = (ps.xp / xp_needed(ps.level).max(0.001)).clamp(0.0, 1.0);
        if levelled {
            tube.restart();
        }
        if tube.to != to {
            tube.to = to;
        }
    }
    if let (true, Ok(mut m)) = (levelled, patch.single_mut()) {
        m.punch(1.3);
    }

    // and the edges of the glass
    if let Ok(mut img) = wash.single_mut() {
        let (peak, pulse) = if feel.flash {
            (HURT_TINT_PEAK, 0.25 + 0.33 * heartbeat(t * beat))
        } else {
            (HURT_TINT_PEAK_REDUCED, 0.28)
        };
        // only the edges are painted, so it takes more of it to be felt
        let hit = 3.2 * peak * p.sting * p.hurt / HURT_TINT_SECS;
        let a = ((low * pulse).max(hit) * 100.0).round() / 100.0;
        let c = danger.with_alpha(a);
        if img.color != c {
            img.color = c;
        }
    }
}

// ------------------------------------------------------------------ whoever is in charge here

/// How a boss is announced: his name is slapped down under the clock this much too large, stays
/// so for as long as it takes to read, and goes up to where it lives. The small ones, and the
/// ones a world belongs to.
const ANNOUNCED: [(f32, f32); 2] = [(1.25, 0.75), (1.55, 1.15)];

/// The beefiest boss alive, on a plate under the clock. It announces him as well: nothing else
/// on the glass says that he has come (`radio.rs` waits for it).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_boss_bar(
    (time, feel, glass): (Res<Time<Real>>, Res<Feel>, super::Glass),
    save: Res<MetaSave>,
    q_boss: Query<(Entity, &Enemy, &Boss, Option<&crate::bosses::Fight>)>,
    squad: Query<Entity, With<super::coop_hud::SquadStrip>>,
    mut bar: Query<&mut Visibility, With<BossBar>>,
    mut plate: Query<(&mut Motion, &mut Node, &Children), With<BossPatch>>,
    mut tube: Query<&mut Meter, With<BossTube>>,
    mut name: Query<&mut Text, With<BossName>>,
    mut liquids: Query<(&mut BackgroundColor, &mut BackgroundGradient)>,
    kids: Query<&Children>,
    mut icons: Query<&mut ImageNode>,
    mut marks: Query<(&FightMark, &mut Node), Without<BossPatch>>,
    (mut painted, mut whose): (Local<Option<(Entity, Color)>>, Local<Option<crate::content::enemies::BossKind>>),
    // who has been announced, and how long ago the last of them was
    mut known: Local<(Vec<Entity>, f32)>,
) {
    let Ok(mut vis) = bar.single_mut() else { return };
    let (known, since) = &mut *known;
    known.retain(|e| q_boss.contains(*e));
    // the one at the door before anything he brought along. (By the table: what a joiner is told of
    // a boss is how much of him is left, out of one, so there they are all as big as each other.) And
    // nobody counts what is left of somebody who has sat down; and who is still under the ground has no
    // name yet: it is slapped down on the stroke with which he is there.
    let big = |b: &Boss| (b.kind.def().is_stage_boss, b.kind.def().hp);
    let first = |a: (bool, f32), b: (bool, f32)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1));
    let here = |b: &Boss, f: Option<&crate::bosses::Fight>| !b.is_done() && !f.is_some_and(|f| crate::bosses::coming(b.kind, f));
    let best = q_boss.iter().filter(|(_, _, b, f)| here(b, *f)).max_by(|a, b| first(big(a.2), big(b.2)).then(b.0.cmp(&a.0)));
    let Some((who, e, b, _)) = best else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    vis.set_if_neq(Visibility::Inherited);
    let Ok(mut tube) = tube.single_mut() else { return };
    let to = (e.hp / e.max_hp.max(1.0)).clamp(0.0, 1.0);
    if tube.to != to {
        tube.to = to;
    }
    if let Ok(mut n) = name.single_mut() {
        kit::say(&mut n, b.kind.def().name.to_uppercase());
    }
    let Ok((mut m, mut n, parts)) = plate.single_mut() else { return };
    let m = m.bypass_change_detection();
    let news = !known.contains(&who);
    if *whose != Some(b.kind) || news {
        *whose = Some(b.kind);
        for (mark, mut node) in &mut marks {
            let line = crate::bosses::marks(b.kind).nth(mark.0);
            node.display = if line.is_some() { Display::Flex } else { Display::None };
            node.left = Val::Percent(line.unwrap_or(0.0) * 100.0);
        }
    }
    if news {
        known.push(who);
        *since = 0.0;
        m.entrance = Entrance::Slap;
        m.replay();
    }
    *since += time.delta_secs().min(feel.step);
    let (large, long) = ANNOUNCED[b.kind.def().is_stage_boss as usize];
    // (a page has a heading where he is written large)
    if glass.has_page() {
        *since = since.max(long);
    }
    let home = kit::ease_out((*since - long) / 0.34);
    m.size = 1.0 + (large - 1.0) * (1.0 - home);
    m.nudge.y = 30.0 * (large - 1.0) / 0.55 * (1.0 - home);
    m.shiver = 6.0 * (1.0 - *since / 0.30).max(0.0);
    // (between his friends and as much on the other side)
    let mid = 0.5 * glass.size().x;
    let beside = squad.iter().filter_map(|e| glass.place(e)).filter(|r| r.max.y > 66.0).map(|r| r.max.x + 10.0).fold(0.0, f32::max);
    let wide = Val::Px((2.0 * (mid - beside)).clamp(300.0, BOSS_W).round());
    if n.width != wide {
        n.width = wide;
    }
    // the colours are the player's own, so they are read, not baked
    let danger = legible(save.accessibility.palette.danger(), 3.0);
    if *painted != Some((tube.fill(), danger)) {
        if let Ok((mut bg, mut body)) = liquids.get_mut(tube.fill()) {
            (bg.0, *body) = (danger, liquid(danger));
            *painted = Some((tube.fill(), danger));
        }
        for kid in parts.iter().flat_map(|k| kids.get(k).ok()).flatten() {
            if let Ok(mut img) = icons.get_mut(*kid) {
                img.color = danger.mix(&Color::WHITE, 0.12);
            }
        }
    }
}

// ------------------------------------------------------------------ what E does here

/// "[use] Open chest (36 gold)": what does it (it may take two, "[left] [right] 1 of 6"), the words,
/// and the small print.
pub(super) fn read_prompt(line: &str) -> (Vec<Does>, &str, Option<&str>) {
    let (mut key, mut rest) = (Vec::new(), "");
    for piece in super::caps::read(line) {
        match piece {
            Piece::Cap(does) => key.push(does),
            Piece::Words(w) => rest = w.trim_start(),
        }
    }
    match rest.strip_suffix(')').and_then(|r| r.split_once(" (")) {
        Some((words, note)) => (key, words, Some(note)),
        None => (key, rest, None),
    }
}

pub fn update_prompt(mut commands: Commands, kit: Res<Kit>, prompt: Res<InteractPrompt>, q_ps: Query<&PlayerState, With<LocalPlayer>>, q: Query<Entity, With<PromptBox>>, mut shown: Local<Option<(Entity, Option<String>, bool)>>) {
    let Ok(at) = q.single() else { return };
    let cost = prompt.0.as_deref().and_then(|l| read_prompt(l).2).and_then(|n| n.strip_suffix(" gold")).and_then(|n| n.parse::<u64>().ok());
    let short = cost.is_some_and(|c| q_ps.single().is_ok_and(|p| p.gold < c));
    if shown.as_ref().is_some_and(|(e, l, s)| *e == at && *l == prompt.0 && *s == short) {
        return;
    }
    // a price that moved is not a new thing to walk up to
    let same = shown.as_ref().is_some_and(|(_, l, _)| match (l, &prompt.0) {
        (Some(a), Some(b)) => read_prompt(a).1 == read_prompt(b).1,
        _ => false,
    });
    *shown = Some((at, prompt.0.clone(), short));
    commands.entity(at).despawn_related::<Children>();
    let Some(line) = &prompt.0 else { return };
    let (key, words, note) = read_prompt(line);
    commands.entity(at).with_children(|c| {
        let motion = if same { Motion::default() } else { Motion::pop(0.0) }.leaning(-0.006);
        c.spawn((kit.paper(Node { padding: UiRect { left: Val::Px(12.0), right: Val::Px(17.0), top: Val::Px(6.0), bottom: Val::Px(10.0) }, ..row(9.0) }), motion)).with_children(|c| {
            for k in key {
                kit.key(c, k, 19.0);
            }
            c.spawn((Text::new(words), kit.font(&kit.display, 18.0), TextColor(INK), TextLayout::new_with_no_wrap()));
            match (cost, note) {
                (Some(n), _) => {
                    c.spawn(row(3.0)).with_children(|c| {
                        c.spawn(kit.patch(Patch::Sign(Sign::Gold), 26.0));
                        c.spawn((Text::new(kit::commas(n as i64)), kit.font(&kit.display, 18.0), TextColor(if short { kit::FADED } else { INK }), TextLayout::new_with_no_wrap()));
                    });
                    if short {
                        c.spawn(kit.scrawl("not yet", 18.0));
                    }
                }
                (None, Some(free)) if free.eq_ignore_ascii_case("free") => {
                    kit.tape(c, Tape::Mint, "FREE", 13.0, 0.03);
                }
                (None, Some(note)) => {
                    c.spawn((kit.print(note, 14.0, kit::FADED), TextLayout::new_with_no_wrap()));
                }
                _ => {}
            }
            if note == Some("hold") {
                c.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(12.0), right: Val::Px(17.0), bottom: Val::Px(4.0), height: Val::Px(5.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(INK.with_alpha(0.14))))
                    .with_child((Held, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(GOLD)));
            }
        });
    });
}

/// How long he has had his finger on it.
pub fn fill_prompt(thumb: Res<crate::door::Thumb>, mut q: Query<&mut Node, With<Held>>) {
    let full = Val::Percent((thumb.0 / crate::door::HOLD * 100.0).clamp(0.0, 100.0));
    for mut n in &mut q {
        if n.width != full {
            n.width = full;
        }
    }
}

// ------------------------------------------------------------------ manners

/// Shorter than this in UI units (the writing made large, in a small window), a screen cannot
/// hold a hand of cards and the HUD under it both. Whoever asked for large writing wants to read
/// the cards.
pub const ROOM_FOR_BOTH: f32 = 600.0;

fn cramped(ui: &UiScale, windows: &Query<&Window, With<bevy::window::PrimaryWindow>>) -> bool {
    windows.iter().next().is_some_and(|w| w.height() / ui.0.max(0.01) < ROOM_FOR_BOTH)
}

/// While a panel is up, whatever sits where its cards go steps aside: the middle always, the
/// bottom when there is not room for both, and the tray and the level also when it has all been put
/// on the table (`table.rs`), which in a cramped place wants the purse's corner too. The tray goes
/// as well while he is down in a squad: a Beacon carries nothing, and how long he has got is
/// written where a full bag would reach (`coop_hud::update_down_panel`). Where there
/// is room for the purse it lies down along the top: its third line would be half under the
/// paper, and half a number is a wrong number.
#[allow(clippy::type_complexity)]
pub fn hide_mid_hud_under_panels(
    phase: Res<RunPhase>,
    ui: Res<UiScale>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    me: Query<&PlayerState, With<LocalPlayer>>,
    squad: Query<(), (With<PlayerVitals>, Without<LocalPlayer>)>,
    mut q: Query<(&mut Visibility, Has<MidHud>, Has<tray::Tray>, Has<LevelHud>, Has<Purse>), Or<(With<MidHud>, With<LowHud>, With<Purse>)>>,
    mut purse: Query<&mut Node, With<Purse>>,
) {
    let paused = *phase == RunPhase::Paused;
    let down = !squad.is_empty() && me.single().is_ok_and(|ps| ps.dead);
    let panel = paused || matches!(*phase, RunPhase::LevelUp | RunPhase::Modal);
    let cramped = panel && cramped(&ui, &windows);
    for (mut v, mid, tray, level, purse) in &mut q {
        let away = if purse { cramped && paused } else { (mid && panel) || cramped || ((tray || level) && paused) || (tray && down) };
        v.set_if_neq(if away { Visibility::Hidden } else { Visibility::Inherited });
    }
    // (the other way round, so that the bonks stay in their corner)
    let (lie, line_up) = if paused { (FlexDirection::RowReverse, AlignItems::Center) } else { (FlexDirection::Column, AlignItems::FlexEnd) };
    for mut n in &mut purse {
        if n.flex_direction != lie {
            (n.flex_direction, n.align_items) = (lie, line_up);
        }
    }
}

/// Keep the in-run panels' bands clear of the HUD: the top band grows while a boss bar is
/// showing, so a level-up or the pause menu never prints over a boss's name, and the bottom
/// band grows with the tray, whose items wrap onto more rows as a build fills out (P03), so a
/// card or a button never lands on one. The table is wide enough to reach the tally, so it
/// starts under it, and has the tray's room. What he has written beside a heading would lie over
/// the end of the boss's bar: it is not up while there is one.
pub fn keep_panels_clear_of_hud(
    phase: Res<RunPhase>,
    ui: Res<UiScale>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    boss_bar: Query<&Visibility, With<BossBar>>,
    tray: Query<&ComputedNode, With<tray::Tray>>,
    mut q: Query<&mut Node, With<super::RunOverlay>>,
    mut remarks: Query<&mut Visibility, (With<super::panels::Remark>, Without<BossBar>)>,
) {
    let boss = boss_bar.iter().any(|v| *v != Visibility::Hidden);
    for mut v in &mut remarks {
        v.set_if_neq(if boss { Visibility::Hidden } else { Visibility::Inherited });
    }
    let paused = *phase == RunPhase::Paused;
    let top = match () {
        _ if boss => crate::config::HUD_TOP_BAND_BOSS,
        _ if paused => 84.0,
        _ => crate::config::HUD_TOP_BAND,
    };
    // ComputedNode sizes are physical pixels; × inverse_scale_factor gives the UI units
    // Val::Px is written in (the same units at every UI scale). Whole units, so layout
    // jitter of a fraction of a pixel never re-lays the panel.
    let bottom = match () {
        _ if cramped(&ui, &windows) => 16.0,
        _ if paused => 74.0,
        _ => crate::config::HUD_BOTTOM_BAND.max(tray.iter().next().map_or(0.0, |c| (c.size().y * c.inverse_scale_factor()).ceil() + tray::LIFT + 8.0)),
    };
    for mut n in &mut q {
        if n.padding.top != Val::Px(top) {
            n.padding.top = Val::Px(top);
        }
        if n.padding.bottom != Val::Px(bottom) {
            n.padding.bottom = Val::Px(bottom);
        }
    }
}

/// The haze inside the Mars storm, thickest at the edges of the glass.
pub fn update_dust_overlay(time: Res<Time<Real>>, storm: Res<crate::events_world::DustStorm>, mut q: Query<(&mut BackgroundColor, &mut ImageNode), With<DustOverlay>>, mut cur: Local<f32>) {
    let target = if storm.player_inside { 1.0 } else { 0.0 };
    *cur += (target - *cur) * (1.0 - (-4.0 * time.delta_secs()).exp());
    let k = (*cur * 100.0).round() / 100.0;
    let dust = |a: f32| Color::srgba(0.72, 0.48, 0.30, a * k);
    if let Ok((mut bg, mut edge)) = q.single_mut() {
        set(&mut bg, BackgroundColor(dust(0.34)));
        if edge.color != dust(0.5) {
            edge.color = dust(0.5);
        }
    }
}
