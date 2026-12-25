//! THE RADIO: everything the game has to say in words, as a transcript under the clock.
//!
//! Two channels, each on its own strip so neither talks over the other: whatever is HAPPENING
//! (`messages::BannerMsg`, one line at a time) and MISSION CONTROL (the first-run lessons,
//! `tutorial.rs`, through [`Radio::control`]). The words arrive the way a teleprinter sends
//! them, with a signal dancing beside them while they do. Never across the middle of the
//! screen: under the clock, or, while a panel has that place, just over the XP line (on it,
//! under the table of the pause, which has buttons all the way down).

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
use bevy::prelude::*;

/// How long one line of news stays up.
const NEWS_SECS: f32 = 2.6;
/// Letters a second, off the teleprinter.
const TYPE_RATE: f32 = 78.0;

/// News still to be read out.
#[derive(Resource, Default)]
pub struct BannerQueue {
    pub current: Option<(String, f32)>,
    pub queue: Vec<String>,
}

/// What Mission Control is saying, if anything.
#[derive(Resource, Default)]
pub struct Radio {
    pub control: Option<&'static str>,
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
}

#[derive(Component)]
pub struct Printed(Channel);
#[derive(Component)]
pub struct ToCome(Channel);
#[derive(Component)]
pub struct StripPatch(Channel);
/// One bar of the dancing signal.
#[derive(Component)]
pub struct Dance(Channel, f32);

pub fn spawn(commands: &mut Commands, kit: &Kit) {
    commands.spawn((RadioRoot, across(Node { top: Val::Px(72.0), ..default() }), GlobalZIndex(60), Pickable::IGNORE)).with_children(|c| {
        c.spawn(Node { align_items: AlignItems::Center, ..column(5.0) }).with_children(|c| {
            for channel in [Channel::News, Channel::Control] {
                let control = channel == Channel::Control;
                c.spawn((
                    Strip { channel, line: String::new(), printed: 0.0, shown: 0, open: false },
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
                    c.spawn((Printed(channel), Text::default(), kit.font(font, size), TextColor(CREAM), Node { flex_shrink: 1.0, ..default() }))
                        .with_child((ToCome(channel), TextSpan::default(), kit.font(font, size), TextColor(Color::NONE)));
                    if control {
                        // who is speaking, stuck over the corner
                        c.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(52.0), top: Val::Px(-9.0), ..default() }).with_children(|c| {
                            kit.tape(c, Tape::Sky, "MISSION CONTROL", 11.0, -0.02);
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

/// Read out the news, print what Mission Control says, and keep the strips where they are not
/// in anybody's way.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_banners(
    time: Res<Time<Real>>,
    (kit, save, radio, phase): (Res<Kit>, Res<MetaSave>, Res<Radio>, Res<RunPhase>),
    mut queue: ResMut<BannerQueue>,
    mut reader: MessageReader<BannerMsg>,
    boss_bar: Query<&Visibility, (With<BossBar>, Without<RadioRoot>)>,
    mut root: Query<&mut Node, (With<RadioRoot>, Without<Strip>)>,
    mut strips: Query<(&mut Strip, &mut Node, &mut Motion)>,
    mut texts: Query<(&Printed, &mut Text, &mut TextColor)>,
    mut spans: Query<(&ToCome, &mut TextSpan)>,
    mut patches: Query<(&StripPatch, &mut ImageNode)>,
    mut bars: Query<(&Dance, &mut UiTransform)>,
) {
    // (a hitch must not eat a line before anybody has read it)
    let dt = time.delta_secs().min(0.1);
    // one line at a time
    queue.queue.extend(reader.read().map(|m| m.0.clone()));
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
    let panel = matches!(*phase, RunPhase::LevelUp | RunPhase::Modal | RunPhase::Paused);
    let boss = boss_bar.iter().any(|v| *v != Visibility::Hidden);
    if let Ok(mut n) = root.single_mut() {
        let (top, bottom) = match () {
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

    for (mut strip, mut node, mut motion) in &mut strips {
        let strip = strip.bypass_change_detection();
        let line = match strip.channel {
            Channel::News => queue.current.as_ref().map(|(s, _)| s.as_str()),
            Channel::Control => radio.control.filter(|_| !panel),
        };
        let Some(line) = line else {
            if strip.open {
                strip.open = false;
                strip.line.clear();
                node.display = Display::None;
            }
            continue;
        };
        let fresh = strip.line != line || !strip.open;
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
                    *img = kit.patch_image(if strip.channel == Channel::Control { Patch::Sign(Sign::Radio) } else { about(line) });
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
