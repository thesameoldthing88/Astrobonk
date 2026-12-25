//! THE RADIO: everything the game has to say in words, as a transcript under the clock.
//!
//! Two channels, each on its own strip so neither talks over the other: whatever is HAPPENING
//! (`messages::BannerMsg`, one line at a time) and whatever is being SAID: Mission Control, who
//! is on the line for most of it, and anybody else with a voice (`voice.rs` decides who speaks
//! and when; this prints it, with the name of whoever it is on a strip of tape). The words
//! arrive the way a teleprinter sends them, with a signal dancing beside them while they do.
//! Never across the middle of the screen: under the clock, or, while a panel has that place,
//! just over the XP line (on it, under the table of the pause, which has buttons all the way
//! down). Where there is no run there is no clock and nothing happening, but there may still be
//! a voice in a kitchen: then the strip is at the foot of the page.

use super::hud::{across, BossBar};
use super::kit::{column, legible, row, Kit, Motion, Tape, CREAM, GOLD, MINT, SKY};
use super::patches::{Patch, Sign};
use crate::content::items::ItemKind;
use crate::content::tomes::TomeKind;
use crate::content::weapons::WeaponKind;
use crate::messages::BannerMsg;
use crate::run::RunPhase;
use crate::save::MetaSave;
use crate::stats::StatKind;
use crate::voice::{Control, Who};
use crate::AppState;
use bevy::prelude::*;

/// How long one line of news stays up.
const NEWS_SECS: f32 = 2.6;
/// Letters a second, off the teleprinter.
const TYPE_RATE: f32 = 78.0;
/// How long what somebody said stays up when they have stopped, for whoever reads more slowly
/// than she talks; and how long if it had an instruction in it.
const LINGER: (f32, f32) = (0.9, 2.6);

/// News still to be read out.
#[derive(Resource, Default)]
pub struct BannerQueue {
    pub current: Option<(String, f32)>,
    pub queue: Vec<String>,
}

#[derive(Component)]
pub struct RadioRoot;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Channel {
    News,
    Control,
}

/// A strip and how far through its line the printer is.
#[derive(Component)]
pub struct Strip {
    channel: Channel,
    line: String,
    printed: f32,
    shown: usize,
    open: bool,
    /// How much longer it stays up with nobody talking.
    linger: f32,
}

impl Strip {
    pub fn is_open(&self) -> bool {
        self.open
    }
}

#[derive(Component)]
pub struct Printed(Channel);
#[derive(Component)]
pub struct ToCome(Channel);
#[derive(Component)]
pub struct StripPatch(Channel);
/// Whose voice it is, on the tape; and what they mean in buttons.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Beside {
    Speaker,
    Hint,
}
/// One bar of the dancing signal.
#[derive(Component)]
pub struct Dance(Channel, f32);

fn spawn(commands: &mut Commands, kit: &Kit) {
    commands.spawn((RadioRoot, across(Node { top: Val::Px(72.0), ..default() }), GlobalZIndex(60), Pickable::IGNORE)).with_children(|c| {
        c.spawn(Node { align_items: AlignItems::Center, ..column(5.0) }).with_children(|c| {
            for channel in [Channel::News, Channel::Control] {
                let control = channel == Channel::Control;
                c.spawn((
                    Strip { channel, line: String::new(), printed: 0.0, shown: 0, open: false, linger: 0.0 },
                    kit.slate(Node {
                        padding: UiRect { left: Val::Px(12.0), right: Val::Px(20.0), top: Val::Px(6.0), bottom: Val::Px(10.0) },
                        max_width: Val::Px(700.0),
                        display: Display::None,
                        ..row(10.0)
                    }),
                    Motion::from(Vec2::new(0.0, -26.0), 0.0),
                ))
                .with_children(|c| {
                    c.spawn((StripPatch(channel), kit.patch(Patch::Sign(Sign::Radio), 34.0)));
                    c.spawn(Node { height: Val::Px(20.0), align_items: AlignItems::Center, column_gap: Val::Px(3.0), flex_shrink: 0.0, ..default() }).with_children(|c| {
                        for i in 0..4 {
                            c.spawn((
                                Dance(channel, i as f32),
                                Node { width: Val::Px(4.0), height: Val::Px(20.0), border_radius: BorderRadius::MAX, ..default() },
                                BackgroundColor(if control { SKY } else { MINT }),
                                UiTransform::default(),
                            ));
                        }
                    });
                    let (font, size) = if control { (&kit.text, 16.0) } else { (&kit.display, 20.0) };
                    // (the tape hangs over the top edge: the words begin below it)
                    let below = UiRect::top(Val::Px(if control { 7.0 } else { 0.0 }));
                    c.spawn(Node { flex_shrink: 1.0, padding: below, ..column(2.0) }).with_children(|c| {
                        c.spawn((Printed(channel), Text::default(), kit.font(font, size), TextColor(CREAM), Node { flex_shrink: 1.0, ..default() }))
                            .with_child((ToCome(channel), TextSpan::default(), kit.font(font, size), TextColor(Color::NONE)));
                        if control {
                            c.spawn((Beside::Hint, Text::default(), kit.font(&kit.display, 16.0), TextColor(GOLD), Node { display: Display::None, ..default() }));
                        }
                    });
                    if control {
                        // who is speaking, stuck over the corner
                        c.spawn((
                            Node { position_type: PositionType::Absolute, left: Val::Px(52.0), top: Val::Px(-9.0), padding: UiRect { left: Val::Px(8.0), right: Val::Px(8.0), top: Val::Px(2.4), bottom: Val::Px(3.3) }, ..default() },
                            kit.strip(Tape::Sky),
                            Motion::tilted(-0.02),
                        ))
                        .with_children(|c| {
                            c.spawn((Beside::Speaker, kit.punched(Tape::Sky, Who::Dot.label(), 11.0)));
                        });
                    }
                });
            }
        });
    });
}

/// Is this bad news? Those lines, and nothing friendly, are printed in the danger colour.
fn grim(line: &str) -> bool {
    const BAD: [&str; 15] = ["STATIC", "RISES", "APPROACHES", "MIMIC!", "ELITE:", "TAGGED", "IS DOWN", "RE DOWN", "CLAIMED", "SUMMONED", "SUN ", "FARSIDE", "NIGHTFALL", "HANGING ON", "ENDED"];
    BAD.iter().any(|b| line.contains(b)) && !line.starts_with("STATIC CASCADE")
}

/// The patch beside a line: a picture of what it is about. The first that fits wins, so the
/// particular come before the general (every other line mentions gold somewhere).
fn about(line: &str) -> Patch {
    let of = |w: &str| line.contains(w);
    // named after a thing he has: the thing itself
    if of("EVOLVED") {
        if let Some(kind) = (0..=u8::MAX).map_while(WeaponKind::from_code).find(|k| line.ends_with(k.def().name)) {
            return Patch::Weapon(kind);
        }
    }
    if let Some(kind) = ItemKind::ALL.into_iter().find(|k| line.contains(&k.def().name.to_ascii_uppercase())) {
        return Patch::Item(kind);
    }
    match () {
        _ if of("NIGHTFALL") => Patch::Tome(TomeKind::Nightfall),
        _ if of("FARSIDE") => Patch::Tome(TomeKind::Horizon),
        _ if of("SUN ") => Patch::Item(ItemKind::DevouredSunShard),
        _ if of("CHANCE") => Patch::Stat(StatKind::MaxHp),
        _ => Patch::Sign(match () {
            _ if of("STATIC CASCADE") || of("DUO:") || of("EVOLVED") => Sign::Evolution,
            _ if of("STATIC") => Sign::Static,
            _ if of("COMET") => Sign::Comet,
            _ if of("MIMIC") => Sign::Chest,
            _ if of("RISES") || of("APPROACHES") || of("SUMMONED") => Sign::Boss,
            _ if of("ELITE:") || of("TAGGED") => Sign::Elite,
            _ if of("TELEPORTER") => Sign::Portal,
            _ if of("CACHE") => Sign::Cache,
            _ if of("LOOT") => Sign::Chest,
            _ if of("SHRINE") => Sign::Shrine,
            _ if of("GREED") => Sign::Greed,
            _ if of("PLANET GIVES") => Sign::Moai,
            _ if of("MICROWAVE") => Sign::Microwave,
            _ if of("CAGE") => Sign::Cage,
            _ if of("STAGE") => Sign::Flag,
            _ if of("REVIVED") || of("DOWN") || of("FEET") => Sign::Sos,
            _ if of("GOLD") => Sign::Gold,
            _ => Sign::Radio,
        }),
    }
}

/// The patch beside what somebody says.
fn face_of(who: Who) -> Patch {
    Patch::Sign(match who {
        Who::Dot | Who::Kitchen => Sign::Radio,
        Who::Static => Sign::Static,
        Who::Judge => Sign::Boss,
        Who::Rover => Sign::Elite,
        Who::Shady => Sign::Vendor,
    })
}

/// Read out the news, print what is said, and keep the strips where they are not in anybody's
/// way.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_banners(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (kit, save, control, phase, state, shop, farewell): (Res<Kit>, Res<MetaSave>, Res<Control>, Res<RunPhase>, Res<State<AppState>>, Res<crate::interact::ShopPanel>, Res<crate::farewell::Farewell>),
    mut queue: ResMut<BannerQueue>,
    mut reader: MessageReader<BannerMsg>,
    boss_bar: Query<&Visibility, (With<BossBar>, Without<RadioRoot>)>,
    mut root: Query<&mut Node, (With<RadioRoot>, Without<Strip>, Without<Beside>)>,
    mut strips: Query<(&mut Strip, &mut Node, &mut Motion), Without<Beside>>,
    mut texts: Query<(&Printed, &mut Text, &mut TextColor), Without<Beside>>,
    mut beside: Query<(&Beside, &mut Text, &mut Node)>,
    mut spans: Query<(&ToCome, &mut TextSpan)>,
    mut patches: Query<(&StripPatch, &mut ImageNode)>,
    mut bars: Query<(&Dance, &mut UiTransform)>,
) {
    if root.is_empty() {
        spawn(&mut commands, &kit);
        return;
    }
    // (a hitch must not eat a line before anybody has read it)
    let dt = time.delta_secs().min(0.1);
    // one line at a time
    queue.queue.extend(reader.read().map(|m| m.0.clone()));
    let playing = *state.get() == AppState::InRun;
    if !playing {
        // yesterday's news
        *queue = BannerQueue::default();
    }
    if let Some((_, left)) = queue.current.as_mut() {
        *left -= dt;
        if *left <= 0.0 {
            queue.current = None;
        }
    }
    if queue.current.is_none() && !queue.queue.is_empty() {
        queue.current = Some((queue.queue.remove(0), NEWS_SECS));
    }

    // under the clock, or under the boss under the clock, or out of the way of the cards
    let panel = playing && matches!(*phase, RunPhase::LevelUp | RunPhase::Modal | RunPhase::Paused);
    let boss = boss_bar.iter().any(|v| *v != Visibility::Hidden);
    if let Ok(mut n) = root.single_mut() {
        let (top, bottom) = match () {
            // (the results have the foot of the page if he has the sky)
            _ if !playing && farewell.room() == Some(JustifyContent::FlexEnd) => (Val::Px(34.0), Val::Auto),
            _ if !playing => (Val::Auto, Val::Px(34.0)),
            // (the table fills everything down to the XP line, buttons and all, and has his
            // level written on it: the strip may have the place of the patch)
            _ if *phase == RunPhase::Paused => (Val::Auto, Val::Px(14.0)),
            _ if panel => (Val::Auto, Val::Px(70.0)),
            _ if boss => (Val::Px(128.0), Val::Auto),
            _ => (Val::Px(76.0), Val::Auto),
        };
        if n.top != top || n.bottom != bottom {
            (n.top, n.bottom) = (top, bottom);
        }
    }
    // Over the cards there is room for one strip, and the news is shorter. And whoever is in the
    // shop can read the bubble.
    let caption = control.caption().filter(|c| save.accessibility.captions && !(panel && queue.current.is_some()) && !(c.who == Who::Shady && shop.open));

    for (mut strip, mut node, mut motion) in &mut strips {
        let strip = strip.bypass_change_detection();
        let line = match strip.channel {
            Channel::News => queue.current.as_ref().map(|(s, _)| s.as_str()),
            Channel::Control => caption.map(|c| c.text),
        };
        let Some(line) = line else {
            strip.linger -= dt;
            if strip.open && (strip.linger <= 0.0 || panel) {
                strip.open = false;
                strip.line.clear();
                node.display = Display::None;
            }
            continue;
        };
        let fresh = strip.line != line || !strip.open;
        if let Some(c) = caption.filter(|_| fresh && strip.channel == Channel::Control) {
            strip.linger = if c.hint.is_some() { LINGER.1 } else { LINGER.0 };
            for (which, mut t, mut n) in &mut beside {
                let words = if *which == Beside::Speaker { c.who.label() } else { c.hint.unwrap_or("") };
                super::kit::say(&mut t, words);
                n.display = if words.is_empty() { Display::None } else { Display::Flex };
            }
        }
        if fresh {
            strip.line = line.to_string();
            (strip.printed, strip.shown) = (0.0, usize::MAX);
            if !strip.open {
                strip.open = true;
                node.display = Display::Flex;
                motion.replay();
            } else {
                motion.punch(0.25);
            }
            for (p, mut img) in &mut patches {
                if p.0 == strip.channel {
                    *img = kit.patch_image(match (strip.channel, caption) {
                        (Channel::Control, Some(c)) => face_of(c.who),
                        _ => about(line),
                    });
                    if strip.channel == Channel::News && matches!(about(line), Patch::Sign(Sign::Boss | Sign::Elite)) {
                        img.color = legible(save.accessibility.palette.danger(), 3.0);
                    }
                }
            }
        }
        // three letters at a time: it looks like a printer and costs a third of the layouts
        strip.printed += dt * TYPE_RATE;
        let all = strip.line.chars().count();
        let upto = ((strip.printed / 3.0) as usize * 3).min(all);
        if upto != strip.shown {
            strip.shown = upto;
            let at = strip.line.char_indices().nth(upto).map_or(strip.line.len(), |(i, _)| i);
            let (now, later) = strip.line.split_at(at);
            for (p, mut t, mut c) in &mut texts {
                if p.0 == strip.channel {
                    super::kit::say(&mut t, now);
                    let ink = match strip.channel {
                        Channel::Control if caption.is_some_and(|c| c.who == Who::Static) => legible(save.accessibility.palette.danger().mix(&CREAM, 0.38), 5.0),
                        Channel::Control => CREAM,
                        Channel::News if grim(&strip.line) => legible(save.accessibility.palette.danger().mix(&CREAM, 0.38), 5.0),
                        Channel::News => GOLD,
                    };
                    super::kit::set(&mut c, TextColor(ink));
                }
            }
            for (p, mut s) in &mut spans {
                if p.0 == strip.channel && s.0 != later {
                    s.0 = later.to_string();
                }
            }
        }
        // the signal dances while there is something on it
        let talking = upto < all;
        let t = time.elapsed_secs();
        for (d, mut tf) in &mut bars {
            if d.0 == strip.channel {
                let wave = 0.5 + 0.5 * (t * (13.0 + 2.3 * d.1) + d.1 * 1.9).sin();
                let h = if talking { 0.25 + 0.75 * wave } else { 0.22 + 0.10 * wave };
                let h = (h * 20.0).round() / 20.0;
                if tf.scale.y != h {
                    tf.scale = Vec2::new(1.0, h);
                }
            }
        }
    }
}
