//! The co-op HUD (GDD §11, P18): the squad, top left (every teammate looking out of their
//! helmet, with their level and their air, or their Beacon's meters), what is happening to us
//! when we are down, the revive we are giving, STATIC CASCADE's link, and a drop-in's autopilot
//! grace. All of it is read from `net::PlayerVitals` (the host writes its own astronauts'; a
//! joiner reads the replicated ones), so host and joiner draw one path. A teammate's Beacon
//! over the horizon is one more thing to point at: `markers.rs` does that.

use super::hud::RIM;
use super::kit::{column, legible, row, Feel, Kit, Meter, Motion, Sticker, Tape, CREAM, GOLD, MINT, SKY, VIOLET};
use super::visor::Visor;
use crate::config::*;
use crate::content::characters::AstronautKind;
use crate::milo::Face;
use crate::net::{NetHero, NetRole, PlayerVitals, VITALS_CLAIMED};
use crate::player::{LocalPlayer, PlayerId};
use crate::run::{PlayerState, RunPhase, RunState};
use bevy::prelude::*;

#[derive(Component)]
pub struct CoopHudRoot;
/// Everybody else, and what is happening to us, top left.
#[derive(Component)]
pub struct SquadStrip;

/// One teammate in the squad strip, and the parts of their row.
#[derive(Component)]
pub struct SquadRow(usize);
#[derive(Component)]
pub struct SquadFace(usize);
#[derive(Component)]
pub struct SquadWords(usize, Words);
#[derive(Component)]
pub struct SquadTube(usize, Tube);

#[derive(Clone, Copy, PartialEq)]
enum Words {
    Name,
    /// What there is to say about them besides: claimed, on autopilot.
    Note,
}

#[derive(Clone, Copy, PartialEq)]
enum Tube {
    Air,
    /// Their Beacon: how far The Static has got, and how far whoever is standing there has.
    Static,
    Revive,
}

#[derive(Component)]
pub struct CascadeLine;
#[derive(Component)]
pub struct CascadeTube;
/// Drop-in grace, Hero's Adrenaline, a friendly chill: what is happening to US.
#[derive(Component)]
pub struct StatusLine;
#[derive(Component)]
pub struct DownPanel;
#[derive(Component)]
pub struct DownTitle;
#[derive(Component)]
pub struct DownHint;
#[derive(Component)]
pub struct DownTube(Tube);
/// The screen souring toward The Static while we are down.
#[derive(Component)]
pub struct DownTint;
/// The revive we are giving, while we stand in a teammate's ring.
#[derive(Component)]
pub struct DownRow;
#[derive(Component)]
pub struct RescueLine;
#[derive(Component)]
pub struct RescueTube;

const MAX_MATES: usize = crate::net::MAX_PLAYERS - 1;
const FACE: f32 = 50.0;

pub fn spawn_coop_hud(mut commands: Commands, kit: Res<Kit>) {
    let kit = &*kit;
    let whole = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
    commands.spawn((CoopHudRoot, whole(), Pickable::IGNORE)).with_children(|root| {
        root.spawn((DownTint, whole(), kit.picture(&kit.edges, Color::NONE), super::hud::ON_THE_GLASS, Pickable::IGNORE));
        // the squad, the cascade's link and our own status, top left
        root.spawn((SquadStrip, super::Taken, Node { position_type: PositionType::Absolute, left: Val::Px(RIM), top: Val::Px(RIM - 2.0), align_items: AlignItems::FlexStart, ..column(6.0) })).with_children(|p| {
            for i in 0..MAX_MATES {
                p.spawn((SquadRow(i), Node { display: Display::None, ..row(8.0) })).with_children(|p| {
                    p.spawn((SquadFace(i), Visor::new(AstronautKind::Buzz, FACE)));
                    p.spawn(Node { align_items: AlignItems::FlexStart, ..column(2.0) }).with_children(|p| {
                        p.spawn((SquadWords(i, Words::Name), Sticker::new("", 14.0, CREAM)));
                        for (tube, high, color) in [(Tube::Air, 14.0, SKY), (Tube::Static, 11.0, VIOLET), (Tube::Revive, 11.0, MINT)] {
                            kit.meter(p, Node { width: Val::Px(132.0), ..default() }, high, color, 1.0).insert(SquadTube(i, tube));
                        }
                        p.spawn((SquadWords(i, Words::Note), Sticker::small("", 13.0, CREAM)));
                    });
                });
            }
            p.spawn((CascadeLine, Node { display: Display::None, align_items: AlignItems::FlexStart, ..column(2.0) })).with_children(|p| {
                p.spawn(Sticker::new("STATIC CASCADE", 14.0, VIOLET.mix(&Color::WHITE, 0.3)));
                kit.bright_meter(p, Node { width: Val::Px(190.0), ..default() }, 13.0, VIOLET, 0.0).insert(CascadeTube);
            });
            p.spawn((StatusLine, Sticker::small("", 14.0, MINT).wrapped(Justify::Left)));
        });
        // us, down: under our feet, so the sky is clear to look for whoever is coming
        root.spawn((
            DownPanel,
            Node { position_type: PositionType::Absolute, bottom: Val::Px(84.0), left: Val::Percent(25.0), width: Val::Percent(50.0), align_items: AlignItems::Center, ..column(6.0) },
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            p.spawn((DownTitle, Sticker::new("YOU'RE DOWN", 46.0, GOLD), Motion::default().throbbing(0.05, 0.6)));
            p.spawn((DownHint, Sticker::small("", 16.0, CREAM).wrapped(Justify::Center)));
            for (tube, words, tape, color) in [(Tube::Static, "THE STATIC", Tape::Violet, VIOLET), (Tube::Revive, "REVIVE", Tape::Mint, MINT)] {
                p.spawn((DownRow, row(8.0))).with_children(|p| {
                    p.spawn(Node { width: Val::Px(112.0), justify_content: JustifyContent::FlexEnd, ..default() }).with_children(|p| {
                        kit.tape(p, tape, words, 14.0, -0.012);
                    });
                    kit.bright_meter(p, Node { width: Val::Px(270.0), ..default() }, 20.0, color, 0.0).insert(DownTube(tube));
                });
            }
        });
        // the revive we are giving, just above the prompt
        root.spawn((RescueLine, Node { position_type: PositionType::Absolute, bottom: Val::Px(150.0), width: Val::Percent(100.0), align_items: AlignItems::Center, ..column(4.0) }, Visibility::Hidden, Pickable::IGNORE)).with_children(|p| {
            p.spawn((RescueLine, Sticker::new("", 22.0, MINT)));
            kit.bright_meter(p, Node { width: Val::Px(250.0), ..default() }, 20.0, MINT, 0.0).insert(RescueTube);
        });
    });
}

pub fn despawn_coop_hud(mut commands: Commands, q: Query<Entity, With<CoopHudRoot>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

/// One teammate as the HUD sees them.
pub struct Mate {
    pub pid: u8,
    pub hero: AstronautKind,
    pub v: PlayerVitals,
    pub pos: Option<Vec3>,
}

impl Mate {
    /// Down, and still there to be got back.
    pub fn calling(&self) -> bool {
        self.v.down && self.v.status & VITALS_CLAIMED == 0
    }
}

/// What everybody's vitals are read with.
pub type Squad<'w, 's> = Query<'w, 's, (&'static PlayerId, &'static PlayerVitals, Option<&'static NetHero>, Option<&'static GlobalTransform>, Has<LocalPlayer>)>;

/// Our PlayerId, and every teammate. On the host each astronaut carries the vitals the host
/// writes; on a joiner the replicated entities do (the server's copy of US included — our
/// own predicted body's vitals are zeroed, so it is skipped).
pub fn squad_view(role: &NetRole, mine: &crate::net::MyPlayerId, q: &Squad) -> (Option<u8>, Vec<Mate>) {
    let client = *role == NetRole::Client;
    let me = if client { mine.0 } else { q.iter().find(|(.., local)| *local).map(|(pid, ..)| pid.0) };
    let mut mates: Vec<Mate> = q
        .iter()
        .filter(|(pid, _, _, _, local)| !(client && *local) && Some(pid.0) != me)
        .map(|(pid, v, hero, tf, _)| Mate {
            pid: pid.0,
            hero: hero.map(|h| crate::net::hero_from_code(h.0)).unwrap_or(AstronautKind::Buzz),
            v: *v,
            pos: tf.map(|t| t.translation()),
        })
        .collect();
    mates.sort_by_key(|m| m.pid);
    (me, mates)
}

/// Show or hide a part of the strip, layout and all.
fn show(node: &mut Mut<Node>, on: bool) {
    let d = if on { Display::Flex } else { Display::None };
    if node.display != d {
        node.display = d;
    }
}

fn pour(m: &mut Mut<Meter>, to: f32) {
    if (m.to - to).abs() > 0.002 {
        m.to = to;
    }
}

/// The squad strip, STATIC CASCADE's link, and our own co-op status line. Also the one
/// place the squad's down / claimed / back-up moments become banners, from the vitals'
/// edges — the same on every machine, however the news arrived.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_squad_hud(
    role: Res<NetRole>,
    mine: Res<crate::net::MyPlayerId>,
    run: Res<RunState>,
    q: Squad,
    q_me: Query<&PlayerState, With<LocalPlayer>>,
    mut rows: Query<(&SquadRow, &mut Node), (Without<SquadTube>, Without<CascadeLine>)>,
    mut faces: Query<(&SquadFace, &mut Visor)>,
    mut words: Query<(&SquadWords, &mut Sticker), Without<StatusLine>>,
    mut tubes: Query<(&SquadTube, &mut Meter, &mut Node), Without<CascadeLine>>,
    mut cascade: Query<&mut Node, With<CascadeLine>>,
    mut link: Query<&mut Meter, (With<CascadeTube>, Without<SquadTube>)>,
    mut status: Query<&mut Sticker, With<StatusLine>>,
    mut banners: MessageWriter<crate::messages::BannerMsg>,
    mut seen: Local<std::collections::HashMap<u8, (bool, bool)>>,
    session: Res<crate::net::SessionState>,
    phase: Res<RunPhase>,
) {
    let (me, mates) = squad_view(&role, &mine, &q);
    for (row, mut node) in &mut rows {
        show(&mut node, mates.get(row.0).is_some());
    }
    for (f, mut v) in &mut faces {
        let Some(m) = mates.get(f.0) else { continue };
        let air = m.v.hp / m.v.max_hp.max(1.0);
        let face = if m.v.down { Face::Out } else if air < 0.3 { Face::Fear } else { Face::Open };
        let empty = m.v.status & VITALS_CLAIMED != 0;
        if (v.suit, v.face, v.empty) != (m.hero, face, empty) {
            (v.suit, v.face, v.empty) = (m.hero, face, empty);
        }
    }
    for (w, mut s) in &mut words {
        let Some(m) = mates.get(w.0) else { continue };
        let claimed = m.v.status & VITALS_CLAIMED != 0;
        match w.1 {
            Words::Name => {
                let who = format!("P{} {}", m.pid + 1, m.hero.def().name);
                Sticker::say(&mut s, if claimed { who } else if m.v.down { format!("{who} IS DOWN") } else { format!("{who}  LV {}", m.v.level) });
                Sticker::paint(&mut s, if claimed { VIOLET.mix(&Color::WHITE, 0.3) } else if m.v.down { GOLD } else { m.hero.def().visor.mix(&Color::WHITE, 0.5) });
            }
            Words::Note => {
                Sticker::say(
                    &mut s,
                    if claimed {
                        "with The Static. back at the next door.".to_string()
                    } else if m.v.grace > 0 {
                        format!("the suit is walking. {} s", m.v.grace)
                    } else {
                        String::new()
                    },
                );
            }
        }
    }
    for (t, mut m, mut node) in &mut tubes {
        let Some(mate) = mates.get(t.0) else { continue };
        show(&mut node, if t.1 == Tube::Air { !mate.v.down } else { mate.calling() });
        let to = match t.1 {
            Tube::Air => mate.v.hp.max(0.0) / mate.v.max_hp.max(1.0),
            Tube::Static => mate.v.static_meter as f32 / 255.0,
            Tube::Revive => mate.v.revive as f32 / 255.0,
        };
        pour(&mut m, to);
    }
    // Banners from the vitals' edges, for everyone in the squad. (Of ourselves it says so in the
    // middle of the glass, `update_down_panel`: only the pause menu can be in front of that.)
    let tell_me = *phase == RunPhase::Paused;
    let everyone: Vec<(u8, bool, bool)> = q
        .iter()
        .filter(|(_, _, _, _, local)| !(*role == NetRole::Client && *local))
        .map(|(pid, v, ..)| (pid.0, v.down, v.status & VITALS_CLAIMED != 0))
        .collect();
    if everyone.len() > 1 {
        for (pid, down, claimed) in &everyone {
            let was = seen.insert(*pid, (*down, *claimed)).unwrap_or((false, false));
            let who = if Some(*pid) == me { None } else { Some(pid + 1) };
            if *down && !was.0 {
                match who {
                    Some(n) => _ = banners.write(crate::messages::BannerMsg(format!("P{n} IS DOWN! STAND IN THEIR RING TO REVIVE"))),
                    None if tell_me => _ = banners.write(crate::messages::BannerMsg("YOU'RE DOWN! HOLD ON FOR A TEAMMATE".into())),
                    None => {}
                }
            }
            if *claimed && !was.1 {
                match who {
                    Some(n) => _ = banners.write(crate::messages::BannerMsg(format!("THE STATIC CLAIMED P{n}"))),
                    None if tell_me => _ = banners.write(crate::messages::BannerMsg("THE STATIC HAS YOU".into())),
                    None => {}
                }
            }
        }
    }
    seen.retain(|pid, _| everyone.iter().any(|(p, ..)| p == pid));

    if let Ok(mut n) = cascade.single_mut() {
        show(&mut n, run.cascade_charge > 0.0);
    }
    if let Ok(mut m) = link.single_mut() {
        pour(&mut m, run.cascade_charge);
    }
    if let (Ok(mut s), Ok(ps)) = (status.single_mut(), q_me.single()) {
        let mut parts: Vec<String> = Vec::new();
        // (everything that is not him or his own shots stands still while this lasts)
        let hushed = session.silence > NET_HOST_SILENCE_SIGN_SECS;
        if hushed {
            parts.push("no word from the host: holding the line".into());
        }
        if ps.grace > 0.0 && !ps.dead {
            parts.push(format!("the suit is walking you. move, and it's yours.  {:.0}", ps.grace.ceil()));
        }
        if ps.adrenaline > 0.0 {
            parts.push(format!("you got somebody up: {:.0}% faster", ADRENALINE_SPEED * 100.0));
        }
        if ps.chill > 0.0 && !ps.dead {
            parts.push("one of ours froze you a little. it thaws.".into());
        }
        Sticker::say(&mut s, parts.join("\n"));
        Sticker::paint(&mut s, if hushed { GOLD } else if ps.chill > 0.0 { SKY } else { MINT });
    }
}

/// Our own Beacon: The Static's meter and the revive, and the screen souring toward The Static
/// as it fills. Claimed, it says when we are back. Only in a squad — solo, going down still
/// ends the run a beat later.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_down_panel(
    time: Res<Time<Real>>,
    phase: Res<RunPhase>,
    feel: Res<Feel>,
    save: Res<crate::save::MetaSave>,
    role: Res<NetRole>,
    mine: Res<crate::net::MyPlayerId>,
    q: Squad,
    q_me: Query<&PlayerState, With<LocalPlayer>>,
    mut panel: Query<&mut Visibility, With<DownPanel>>,
    mut title: Query<&mut Sticker, (With<DownTitle>, Without<DownHint>)>,
    mut hint: Query<&mut Sticker, With<DownHint>>,
    mut tubes: Query<(&DownTube, &mut Meter)>,
    mut rows: Query<&mut Node, With<DownRow>>,
    mut tint: Query<&mut ImageNode, With<DownTint>>,
) {
    let Ok(ps) = q_me.single() else { return };
    let (_, mates) = squad_view(&role, &mine, &q);
    // a card panel or the pause menu takes the middle of the screen: the tint stays, the
    // panel steps aside
    let behind = matches!(*phase, RunPhase::LevelUp | RunPhase::Modal | RunPhase::Paused);
    let down = ps.dead && !mates.is_empty();
    if let Ok(mut vis) = panel.single_mut() {
        vis.set_if_neq(if down && !behind { Visibility::Inherited } else { Visibility::Hidden });
    }
    if let Ok(mut img) = tint.single_mut() {
        // a slow breath (well under 3 Hz), steady under photosensitivity
        let breathe = if feel.flash { 0.85 + 0.15 * (time.elapsed_secs() * 1.2).sin() } else { 1.0 };
        let a = if !down {
            0.0
        } else if ps.claimed {
            1.0
        } else {
            (0.30 + 0.65 * ps.static_meter) * breathe
        };
        let c = VIOLET.mix(&Color::BLACK, 0.45).with_alpha((a * 64.0).round() / 64.0);
        if img.color != c {
            img.color = c;
        }
    }
    if !down {
        return;
    }
    let standing = mates.iter().filter(|m| !m.v.down).count();
    if let Ok(mut s) = title.single_mut() {
        Sticker::say(&mut s, if ps.claimed { "THE STATIC HAS YOU" } else { "YOU'RE DOWN" });
        Sticker::paint(&mut s, if ps.claimed { VIOLET.mix(&Color::WHITE, 0.3) } else { legible(save.accessibility.palette.danger(), 4.5) });
    }
    if let Ok(mut s) = hint.single_mut() {
        Sticker::say(
            &mut s,
            if ps.claimed {
                "The next door brings you back, at half HP.".to_string()
            } else if standing == 0 {
                "Your Beacon is calling. Nobody is left standing to hear it.".to_string()
            } else {
                format!("Your Beacon is calling. A teammate in your ring for {REVIVE_SECS:.0} s gets you up.")
            },
        );
    }
    for (t, mut m) in &mut tubes {
        pour(&mut m, if t.0 == Tube::Static { ps.static_meter } else { ps.revive });
    }
    // claimed, neither of them means anything any more
    let display = if ps.claimed { Display::None } else { Display::Flex };
    for mut n in &mut rows {
        if n.display != display {
            n.display = display;
        }
    }
}

/// The revive WE are giving: standing in a teammate's ring, the line shows their progress.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_rescue_line(
    phase: Res<RunPhase>,
    role: Res<NetRole>,
    mine: Res<crate::net::MyPlayerId>,
    planet: Res<crate::planet::CurrentPlanet>,
    q: Squad,
    q_me: Query<(&crate::player::Player, &PlayerState), With<LocalPlayer>>,
    mut line: Query<&mut Visibility, (With<RescueLine>, Without<Sticker>)>,
    mut words: Query<&mut Sticker, With<RescueLine>>,
    mut tube: Query<&mut Meter, With<RescueTube>>,
) {
    let (_, mates) = squad_view(&role, &mine, &q);
    let who = q_me.single().ok().filter(|(_, ps)| !ps.dead && *phase == RunPhase::Playing).and_then(|(p, _)| {
        mates.iter().find(|m| m.calling() && m.pos.is_some_and(|pos| crate::sphere::arc_dist(p.dir, pos.normalize_or_zero(), planet.radius) <= REVIVE_RADIUS + 0.5))
    });
    if let Ok(mut vis) = line.single_mut() {
        vis.set_if_neq(if who.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    let Some(m) = who else { return };
    if let Ok(mut s) = words.single_mut() {
        Sticker::say(&mut s, format!("BRINGING P{} BACK", m.pid + 1));
    }
    if let Ok(mut t) = tube.single_mut() {
        pour(&mut t, m.v.revive as f32 / 255.0);
    }
}
