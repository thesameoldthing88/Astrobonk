//! What the buttons on the out-of-run screens DO: the title, the wardrobe, the planet and tier
//! select, the results, the address entry. How the pages look is `front.rs` and the modules it
//! lists; the tomes keep their own buttons (`shelf.rs`).

use super::peel::Peel;
use crate::content::characters::SuitKind;
use crate::content::planets::PlanetKind;
use crate::input::{Act, Acts};
use crate::messages::{Sfx, SfxMsg};
use crate::run::RunState;
use crate::save::MetaSave;
use crate::suits::WardrobeFocus;
use crate::AppState;
use bevy::app::AppExit;
use bevy::prelude::*;

#[derive(Resource, Clone, Copy)]
pub struct Selected {
    /// The suit picked in the wardrobe.
    pub character: SuitKind,
    pub planet: PlanetKind,
    pub tier: u32,
    pub daily: bool,
    /// Picking a suit to JOIN someone's run in: the pick returns to the address entry
    /// instead of going on to the planet select (the host picks the world).
    pub joining: bool,
}

impl Default for Selected {
    fn default() -> Self {
        Self { character: SuitKind::Buzz, planet: PlanetKind::Moon, tier: 1, daily: false, joining: false }
    }
}

impl Selected {
    /// The suit he wore the last time, and where he went in it, as far as he still may.
    pub fn last(save: &MetaSave) -> Self {
        let character = save.last_suit.filter(|s| save.unlocked_suits.contains(s)).unwrap_or(SuitKind::Buzz);
        let (planet, tier) = save.last_trip.map_or((PlanetKind::Moon, 1), |(p, t)| save.as_far_as(p, t));
        Self { character, planet, tier, ..default() }
    }
}

#[derive(Component)]
pub struct MenuRoot;

/// One enum-tagged component for all main-menu buttons — keeps the input system under
/// Bevy's 16-param cap (one query instead of six).
#[derive(Component, Clone, Copy, PartialEq)]
pub enum MenuBtn {
    Launch,
    Daily,
    Tomes,
    Quests,
    Settings,
    Quit,
    /// Open this machine to joiners, then play as normal — it is a listen server, so the
    /// host is a player too.
    HostCoop,
    /// Open the address entry.
    JoinCoop,
    JoinConfirm,
    JoinCancel,
}

/// Is the address entry showing?
#[derive(Resource, Default)]
pub struct JoinOpen(pub bool);

/// What there is to say about playing together: the address this machine is open at, why nobody
/// answers. It goes on a slip of paper beside the buttons, and it knows what it is about, because
/// there are pages that only want to hear of that, and because it goes when that is over.
/// Without it a failed host (port already taken) is completely silent to the player.
#[derive(Resource, Default)]
pub struct CoopNote {
    about: About,
    pub words: String,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum About {
    /// The session he is in, or would like to open.
    #[default]
    Session,
    /// Getting into somebody else's: the card the address is typed on prints this.
    Joining,
    /// He was in one, it is over, and this is why. The page that says how it went prints this.
    Parted,
}

impl CoopNote {
    pub fn say(&mut self, about: About, words: impl Into<String>) {
        (self.about, self.words) = (about, words.into());
    }

    pub fn clear(&mut self) {
        self.words.clear();
    }

    /// What there is to say about this.
    pub fn on(&self, about: About) -> &str {
        if self.about == about { &self.words } else { "" }
    }
}

/// One of the four parts it is printed in (`front::parts`).
#[derive(Component)]
pub struct CoopNoteText(pub usize);

/// The address-entry overlay shown after JOIN CO-OP.
#[derive(Component)]
pub struct JoinPanel;
#[derive(Component)]
pub struct JoinAddrText;

/// What the player has typed so far. It starts with the address he tried last (or with this very
/// machine: the first thing anybody tries is two of them side by side); and whatever is there when
/// the card goes up is only marked (the second field), so that the first thing typed takes its
/// place. A friend with the host's address in his ear used to get it behind the old one.
#[derive(Resource)]
pub struct JoinAddr(pub String, pub bool);

impl Default for JoinAddr {
    fn default() -> Self {
        Self("127.0.0.1".into(), true)
    }
}

/// As long as an address gets with a port behind it.
const ADDR_LONG: usize = 21;

impl JoinAddr {
    pub fn last(save: &MetaSave) -> Self {
        crate::net::parse_address(&save.last_address).map_or_else(Self::default, |_| Self(save.last_address.clone(), true))
    }

    /// One more figure (and what is marked goes for it).
    pub fn write(&mut self, c: char) {
        if std::mem::take(&mut self.1) {
            self.0.clear();
        }
        if self.0.len() < ADDR_LONG {
            self.0.push(c);
        }
    }

    /// One less. (What is marked goes as one.)
    pub fn rub_out(&mut self) {
        if std::mem::take(&mut self.1) {
            self.0.clear();
        } else {
            self.0.pop();
        }
    }
}

/// An address mostly arrives in a message, and there it is copied.
pub fn paste(addr: &mut JoinAddr, note: &mut CoopNote) -> bool {
    let copied = arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default();
    match address_in(&copied) {
        Some(a) => {
            *addr = JoinAddr(a, false);
            note.clear();
            true
        }
        None => {
            note.say(About::Joining, "There is no address in what you copied.");
            false
        }
    }
}
#[derive(Component)]
pub struct SidePanel;

#[derive(Resource, Default, Clone, Copy, PartialEq)]
pub enum MenuTab {
    #[default]
    None,
    Quests,
}

/// A suit in the wardrobe grid, and whether it is unlocked (wearable).
#[derive(Component)]
pub struct SuitCard(pub SuitKind, pub bool);
#[derive(Component)]
pub struct PlanetCard(pub PlanetKind, pub u32);
#[derive(Component)]
pub struct BackBtn;
/// Wear what he has on.
#[derive(Component)]
pub struct WearBtn;

// ------------------------------------------------------------- main menu

pub use super::title::spawn_main_menu;

pub fn despawn_menu(mut commands: Commands, q: Query<Entity, With<MenuRoot>>) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn main_menu_input(
    mut commands: Commands,
    menu_btns: Query<(&Interaction, &MenuBtn), Changed<Interaction>>,
    mut tab: ResMut<MenuTab>,
    mut selected: ResMut<Selected>,
    mut settings_open: ResMut<crate::ui::settings::SettingsOpen>,
    mut next: ResMut<Peel>,
    acts: Res<Acts>,
    mut exit: MessageWriter<AppExit>,
    mut sfx: MessageWriter<SfxMsg>,
    // Bundled: this system is at Bevy's 16-system-param cap and already uses this trick.
    mut coop: (
        Res<bevy_replicon::prelude::RepliconChannels>,
        Res<JoinAddr>,
        ResMut<JoinOpen>,
        ResMut<CoopNote>,
        Res<crate::net::NetRole>,
        MessageWriter<crate::net::LeaveSession>,
        ResMut<MetaSave>,
    ),
) {
    let (channels, addr, join_open, coop_note, role, leave, save) = &mut coop;
    let clicked = menu_btns.iter().filter(|(i, _)| **i == Interaction::Pressed).map(|(_, b)| *b);
    // the big button answers to the big keys (the address entry has its own ENTER)
    let big = acts.just(Act::Big) && !join_open.0;
    if acts.just(Act::Back) && *tab == MenuTab::Quests && !settings_open.0 && !join_open.0 {
        *tab = MenuTab::None;
        sfx.write(SfxMsg(Sfx::Close));
    }
    for btn in clicked.chain(big.then_some(MenuBtn::Launch)) {
        // A full-screen overlay does not block the buttons behind it — Bevy still delivers
        // Interaction to them. Without this guard, clicking CONNECT also pressed HOST CO-OP
        // underneath, and the machine became a client AND a host at once. The settings card
        // covers LAUNCH, the co-op row and QUIT, so it gets the same guard (its overlay also
        // blocks focus; this is the backstop).
        if (join_open.0 && !matches!(btn, MenuBtn::JoinConfirm | MenuBtn::JoinCancel)) || settings_open.0 {
            continue;
        }
        match btn {
            // The same button again stops what it started: a host that backed out of the
            // suit pick stops listening, a joiner still waiting for a world gives up.
            MenuBtn::HostCoop if **role == crate::net::NetRole::Host => {
                leave.write(crate::net::LeaveSession);
                sfx.write(SfxMsg(Sfx::Click));
            }
            MenuBtn::JoinCoop if **role == crate::net::NetRole::Client => {
                leave.write(crate::net::LeaveSession);
                sfx.write(SfxMsg(Sfx::Click));
            }
            MenuBtn::HostCoop | MenuBtn::JoinCoop if role.is_networked() => {
                let first = if **role == crate::net::NetRole::Host { "You are hosting already. STOP HOSTING first." } else { "You are in somebody's session. LEAVE SESSION first." };
                coop_note.say(About::Session, first);
                sfx.write(SfxMsg(Sfx::Deny));
            }
            // A joiner plays the HOST'S run, entered when its seed arrives. Starting one of
            // our own here would build a world from a local seed while still connected, and
            // the host's run would never replace it. What he can do till then is change (L67).
            MenuBtn::Launch if **role == crate::net::NetRole::Client => {
                (selected.joining, selected.daily) = (false, false);
                next.set(AppState::CharSelect);
                sfx.write(SfxMsg(Sfx::Click));
                return;
            }
            MenuBtn::Daily if **role == crate::net::NetRole::Client => {
                coop_note.say(About::Session, "You are in the host's session, and the host picks the world. To play on your own: LEAVE SESSION first.");
                sfx.write(SfxMsg(Sfx::Deny));
            }
            MenuBtn::HostCoop => {
                selected.joining = false;
                selected.daily = false;
                // Start listening, then fall through to the normal flow — the host picks a
                // character and planet as usual and joiners arrive once it is in a run.
                match crate::net::start_host(&mut commands, &channels, crate::net::DEFAULT_PORT) {
                    Ok(()) => {
                        coop_note.say(About::Session, crate::net::hosting_note(crate::net::DEFAULT_PORT));
                        next.set(AppState::CharSelect);
                        sfx.write(SfxMsg(Sfx::Click));
                    }
                    Err(e) => {
                        coop_note.say(About::Session, format!("HOST FAILED: {e}"));
                        sfx.write(SfxMsg(Sfx::Deny));
                    }
                }
            }
            MenuBtn::JoinCoop => {
                // Suit first, like the host: the joiner wears whichever it picks, and the host
                // seats (and every client draws) that suit. The pick comes back here with
                // the address entry open.
                selected.joining = true;
                selected.daily = false;
                coop_note.clear();
                next.set(AppState::CharSelect);
                sfx.write(SfxMsg(Sfx::Click));
                return;
            }
            MenuBtn::JoinCancel => {
                join_open.0 = false;
                selected.joining = false;
            }
            MenuBtn::JoinConfirm => {
                let on = try_join(&mut commands, channels, &addr.0, selected.character, coop_note, join_open, **role, save);
                sfx.write(SfxMsg(if on { Sfx::Click } else { Sfx::Deny }));
            }
            MenuBtn::Launch => {
                selected.daily = false;
                selected.joining = false;
                if **role == crate::net::NetRole::Solo {
                    // (whatever came of the last evening together, this one is his own)
                    coop_note.clear();
                }
                next.set(AppState::CharSelect);
                sfx.write(SfxMsg(Sfx::Click));
                return;
            }
            MenuBtn::Daily => {
                // daily = fixed Moon T1 on today's shared seed; player still picks a suit
                selected.daily = true;
                selected.joining = false;
                if **role == crate::net::NetRole::Solo {
                    coop_note.clear();
                }
                next.set(AppState::CharSelect);
                sfx.write(SfxMsg(Sfx::Click));
                return;
            }
            MenuBtn::Settings => {
                settings_open.0 = true;
                sfx.write(SfxMsg(Sfx::Click));
                return;
            }
            MenuBtn::Quit => {
                exit.write(AppExit::Success);
            }
            MenuBtn::Tomes => {
                // 23 tomes want a screen of their own, not a side list
                next.set(AppState::Tomes);
                sfx.write(SfxMsg(Sfx::Click));
                return;
            }
            MenuBtn::Quests => {
                *tab = if *tab == MenuTab::Quests { MenuTab::None } else { MenuTab::Quests };
                sfx.write(SfxMsg(if *tab == MenuTab::Quests { Sfx::Open } else { Sfx::Close }));
            }
        }
    }
}

// ------------------------------------------------------------- the pages somebody else lays out

pub use super::receipt::spawn_results;
pub use super::shelf::{refresh_tome_library, spawn_tome_library, tome_library_input};

// ------------------------------------------------------------- suit wardrobe

pub use super::wardrobe::{spawn_char_select, wardrobe_focus};

#[allow(clippy::too_many_arguments)]
pub fn char_select_input(
    acts: Res<Acts>,
    cards: Query<(&Interaction, &SuitCard), Changed<Interaction>>,
    ways: Query<(&Interaction, Has<BackBtn>), (Changed<Interaction>, Or<(With<BackBtn>, With<WearBtn>)>)>,
    focus: Res<WardrobeFocus>,
    mut selected: ResMut<Selected>,
    save: Res<MetaSave>,
    mut run: ResMut<RunState>,
    mut next: ResMut<Peel>,
    mut sfx: MessageWriter<SfxMsg>,
    mut join_open: ResMut<JoinOpen>,
    role: Res<crate::net::NetRole>,
) {
    let mut pressed = [false; 2];
    for (_, back) in ways.iter().filter(|(i, _)| **i == Interaction::Pressed) {
        pressed[back as usize] = true;
    }
    // the button, and the big keys, mean whichever he is trying on
    let wear = pressed[0] || acts.just(Act::Big);
    let clicked = cards.iter().find(|(i, _)| **i == Interaction::Pressed).map(|(_, c)| (c.0, c.1));
    if let Some((suit, unlocked)) = clicked.or(wear.then_some((focus.suit, focus.unlocked))) {
        // a locked suit is only tried on (the mannequin shows its silhouette)
        if !unlocked {
            sfx.write(SfxMsg(Sfx::Deny));
        } else {
            selected.character = suit;
            crate::playlog::line(format!("SUIT {}", suit.def().name));
            if *role == crate::net::NetRole::Client {
                // Already in somebody's session: this is what he drops in next time, and the
                // host hears of it with his first heartbeat there (`net::PlayerBuildMsg`).
                // Never on to a run of his own.
                run.character = suit;
                next.set(AppState::MainMenu);
                sfx.write(SfxMsg(Sfx::Click));
            } else if selected.joining {
                // A fresh sheet in the picked suit; the seed, world and clock all arrive
                // from the host's snapshots once connected, but the suit is ours.
                *run = RunState::new(suit, crate::content::planets::PlanetKind::Moon, 1, &save);
                join_open.0 = true;
                next.set(AppState::MainMenu);
                sfx.write(SfxMsg(Sfx::Click));
            } else if selected.daily {
                // build the daily run directly: today's shared seed, fixed Moon T1
                *run = RunState::new(suit, crate::content::planets::PlanetKind::Moon, 1, &save);
                run.run_seed = crate::run::daily_seed(crate::run::today());
                run.is_daily = true;
                next.set(AppState::InRun);
                sfx.write(SfxMsg(Sfx::Teleport));
            } else {
                next.set(AppState::PlanetSelect);
                sfx.write(SfxMsg(Sfx::Click));
            }
        }
    }
    if pressed[1] || acts.just(Act::Back) {
        selected.joining = false;
        next.set(AppState::MainMenu);
        sfx.write(SfxMsg(Sfx::Click));
    }
}

// ------------------------------------------------------------- planet select

pub use super::route::spawn_planet_select;

/// A click goes. The finger takes the gold button along to whichever tier it lies on, and the
/// figures to a tier of the world it is on; ENTER and SPACE go where it is.
#[allow(clippy::too_many_arguments)]
pub fn planet_select_input(
    acts: Res<Acts>,
    finger: Res<super::finger::Finger>,
    cards: Query<(Ref<Interaction>, &PlanetCard)>,
    back: Query<&Interaction, (Changed<Interaction>, With<BackBtn>)>,
    mut selected: ResMut<Selected>,
    save: Res<MetaSave>,
    mut run: ResMut<RunState>,
    mut next: ResMut<Peel>,
    mut sfx: MessageWriter<SfxMsg>,
    role: Res<crate::net::NetRole>,
) {
    let deepest = PlanetKind::max_tier(selected.planet);
    let figure = (1..=3).find(|t| *t <= deepest && acts.just(Act::Card(*t as u8 - 1))).map(|t| (selected.planet, t));
    let now = (selected.planet, selected.tier);
    if let Some((planet, tier)) = figure.filter(|s| *s != now) {
        // (a tier with a lock on it stays where it is)
        let open = save.is_open(planet, tier);
        if open {
            (selected.planet, selected.tier) = (planet, tier);
        }
        sfx.write(SfxMsg(if open { Sfx::Hover } else { Sfx::Deny }));
    } else if let Some((_, c)) = finger.on().and_then(|e| cards.get(e).ok()).filter(|(_, c)| (c.0, c.1) != now) {
        (selected.planet, selected.tier) = (c.0, c.1);
    }
    // the big keys mean the tier with the big button (there is one card for every open tier)
    let big = acts.just(Act::Big);
    // (once, not for as long as the button is down: every time is another world)
    let clicked = cards.iter().find(|(i, _)| i.is_changed() && **i == Interaction::Pressed);
    let meant = clicked.or_else(|| cards.iter().find(|(_, c)| big && (c.0, c.1) == (selected.planet, selected.tier)));
    if let Some((_, c)) = meant {
        if *role == crate::net::NetRole::Client {
            // Same backstop as char_select_input: the host picks a joiner's world.
            next.set(AppState::MainMenu);
        } else {
            selected.planet = c.0;
            selected.tier = c.1;
            *run = RunState::new(selected.character, selected.planet, selected.tier, &save);
            next.set(AppState::InRun);
            sfx.write(SfxMsg(Sfx::Teleport));
        }
    } else if back.iter().any(|i| *i == Interaction::Pressed) || acts.just(Act::Back) {
        next.set(AppState::CharSelect);
        sfx.write(SfxMsg(Sfx::Click));
    }
}

// ------------------------------------------------------------- results

#[derive(Component, Clone, Copy, PartialEq)]
pub enum ResultsBtn {
    /// The same again, now.
    Again,
    WhereTo,
    /// Somebody else drives: something else to wear is all a joiner has to decide.
    Wardrobe,
    /// What the silver is for.
    Tomes,
    Title,
}

/// Seconds the page has to be up before SPACE is an answer to it.
const LANDED: f32 = 1.0;

/// ENTER goes again from the first frame the page is up: the run that has just ended, in the same
/// suit, from the crash site. A joiner goes when his host goes, from wherever he is waiting
/// (`client_follow_host_run`), so to him it means the wardrobe, which is what his page says.
/// SPACE means the same, but it is also how he jumps, and he may have been in the middle of one
/// when the last of them went through the door: it counts when the page has been up for a moment,
/// and after a run that was won, not before the receipt is out.
#[allow(clippy::too_many_arguments)]
pub fn results_input(
    time: Res<Time<Real>>,
    acts: Res<Acts>,
    ways: Query<(&Interaction, &ResultsBtn), Changed<Interaction>>,
    page: Query<&ResultsBtn>,
    receipt: Query<&super::receipt::Paper>,
    data: Res<crate::director::ResultsData>,
    role: Res<crate::net::NetRole>,
    save: Res<MetaSave>,
    mut run: ResMut<RunState>,
    mut selected: ResMut<Selected>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<SfxMsg>,
    // when this page went up
    mut up: Local<Option<(Entity, f32)>>,
    root: Query<Entity, With<MenuRoot>>,
) {
    let now = time.elapsed_secs();
    let since = match root.iter().next() {
        Some(e) if up.is_none_or(|(was, _)| was != e) => {
            *up = Some((e, now));
            0.0
        }
        _ => up.map_or(0.0, |(_, at)| now - at),
    };
    let landed = since > LANDED && (!data.victory || receipt.iter().all(|r| r.is_out()));
    let mut way = ways.iter().find(|(i, _)| **i == Interaction::Pressed).map(|(_, w)| *w);
    if acts.just(Act::Big) && (landed || !acts.by_reflex(Act::Big)) {
        way = page.iter().copied().find(|b| matches!(b, ResultsBtn::Again | ResultsBtn::Wardrobe));
    } else if acts.just(Act::Back) {
        way = Some(ResultsBtn::Title);
    }
    if *role == crate::net::NetRole::Client && matches!(way, Some(ResultsBtn::Again | ResultsBtn::WhereTo)) {
        way = Some(ResultsBtn::Wardrobe); // (a world of his own would never meet the host's)
    }
    // (the world of a host who has gone may be one that he has not charted himself)
    let (suit, daily) = (run.character, run.is_daily);
    let (planet, tier) = save.as_far_as(run.chain.first().copied().unwrap_or(PlanetKind::Moon), run.tier);
    match way {
        Some(ResultsBtn::Again) => {
            *run = RunState::new(suit, planet, tier, &save);
            if daily {
                // today's, which after midnight is another one
                run.run_seed = crate::run::daily_seed(crate::run::today());
                run.is_daily = true;
            }
            next.set(AppState::InRun);
            sfx.write(SfxMsg(Sfx::Teleport));
        }
        Some(ResultsBtn::WhereTo) => {
            // in what he has on; and whoever has just opened the next tier wants to go there
            let tier = if data.victory && save.is_open(planet, tier + 1) { tier + 1 } else { tier };
            *selected = Selected { character: suit, planet, tier, daily: false, joining: false };
            next.set(AppState::PlanetSelect);
            sfx.write(SfxMsg(Sfx::Click));
        }
        Some(ResultsBtn::Wardrobe) => {
            // (and should the host have left meanwhile, he goes on from there on his own)
            *selected = Selected { character: suit, planet, tier, daily: false, joining: false };
            next.set(AppState::CharSelect);
            sfx.write(SfxMsg(Sfx::Click));
        }
        Some(to @ (ResultsBtn::Tomes | ResultsBtn::Title)) => {
            next.set(if to == ResultsBtn::Tomes { AppState::Tomes } else { AppState::MainMenu });
            sfx.write(SfxMsg(Sfx::Click));
        }
        None => {}
    }
}

/// Put up and take down the address entry, and keep it in step with what is typed.
pub fn join_panel_sync(
    mut commands: Commands,
    open: Res<JoinOpen>,
    mut addr: ResMut<JoinAddr>,
    note: Res<CoopNote>,
    selected: Res<Selected>,
    (kit, acts): (Res<super::kit::Kit>, Res<Acts>),
    panel: Query<Entity, With<JoinPanel>>,
    mut typed: Query<(&mut Text, &mut TextFont, &mut BackgroundColor), (With<JoinAddrText>, Without<super::title::JoinSaid>)>,
    mut said: Query<(&mut Text, &mut Node), With<super::title::JoinSaid>>,
) {
    if open.0 && panel.is_empty() {
        addr.1 = true;
        super::title::join_card(&mut commands, &kit, &selected, &addr, acts.on_pad());
    } else if !open.0 {
        for e in &panel {
            commands.entity(e).despawn();
        }
    }
    if open.0 {
        super::title::join_said(&kit, &addr, &note, &mut typed, &mut said);
    }
}

/// Shared by the CONNECT button and the ENTER key, so the two cannot drift apart. Says whether
/// somebody is being called.
#[allow(clippy::too_many_arguments)]
pub fn try_join(
    commands: &mut Commands,
    channels: &bevy_replicon::prelude::RepliconChannels,
    addr: &str,
    // the suit picked for this join: the connect token names it, and the host seats it
    hero: SuitKind,
    note: &mut CoopNote,
    open: &mut JoinOpen,
    role: crate::net::NetRole,
    save: &mut MetaSave,
) -> bool {
    if role.is_networked() {
        note.say(About::Joining, "You are in a session already. The same button ends it.");
        open.0 = false;
        return false;
    }
    let addr = addr.trim();
    match crate::net::parse_address(addr) {
        Some((ip, port)) => match crate::net::start_join(commands, channels, ip, port, hero) {
            Ok(()) => {
                // Deliberately NO state change: a client must not build a world from its own
                // seed. `client_follow_host_run` enters the run once the host's snapshot lands.
                note.say(About::Joining, format!("CONNECTING to {addr}: waiting for the host's world... LEAVE SESSION gives up."));
                open.0 = false;
                if save.last_address != addr {
                    save.last_address = addr.into();
                    save.save();
                }
                return true;
            }
            Err(e) => note.say(About::Joining, format!("JOIN FAILED: {e}")),
        },
        None => note.say(About::Joining, format!("{addr} is not a whole address: four numbers with dots between them.")),
    }
    false
}

/// The address in what somebody sent him, whatever he wrote round it.
fn address_in(message: &str) -> Option<String> {
    let mut pieces = message.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ':'))).map(|s| s.trim_matches(['.', ':']));
    pieces.find(|s| crate::net::parse_address(s).is_some()).map(String::from)
}

pub fn self_check() -> Result<(), String> {
    for (sent, want) in [("192.168.1.42", Some("192.168.1.42")), ("It's 10.0.0.7:50112. Come over", Some("10.0.0.7:50112")), ("join me on 26.12.2026 at 20:15: 192.168.0.3", Some("192.168.0.3")), ("my place", None), ("", None)] {
        if address_in(sent).as_deref() != want {
            return Err(format!("the address in '{sent}' is not {:?}", address_in(sent)));
        }
    }
    // one key at a time: what was there is only marked, and an address has an end
    let mut a = JoinAddr("127.0.0.1".into(), true);
    "10.0.0.71".chars().for_each(|c| a.write(c));
    a.rub_out();
    if a.0 != "10.0.0.7" {
        return Err(format!("somebody wrote 10.0.0.7 and it says '{}'", a.0));
    }
    "777777777777777777777777".chars().for_each(|c| a.write(c));
    let mut b = JoinAddr("127.0.0.1".into(), true);
    b.rub_out();
    if a.0.len() != ADDR_LONG || !b.0.is_empty() {
        return Err(format!("an address of {} figures, and '{}' left of one that was marked", a.0.len(), b.0));
    }
    Ok(())
}

/// Type an address, or paste it. Digits, dots and the colon before a port only: this is an IP field, so
/// filtering here is simpler than validating a mess later, and it makes a typo impossible to submit.
pub fn join_addr_input(
    mut commands: Commands,
    (mut acts, keys): (ResMut<Acts>, Res<ButtonInput<KeyCode>>),
    mut open: ResMut<JoinOpen>,
    mut addr: ResMut<JoinAddr>,
    mut note: ResMut<CoopNote>,
    channels: Res<bevy_replicon::prelude::RepliconChannels>,
    role: Res<crate::net::NetRole>,
    mut selected: ResMut<Selected>,
    mut save: ResMut<MetaSave>,
    mut sfx: MessageWriter<SfxMsg>,
    mut typed: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut finger: ResMut<super::finger::Finger>,
) {
    // (whatever a key does elsewhere, here it writes)
    if acts.typing != open.0 {
        acts.typing = open.0;
    }
    if !open.0 {
        typed.clear();
        return;
    }
    // (whatever answers here is used up: with the card gone, the same ENTER was LAUNCH, and put the
    // joiner in the wardrobe while he waited for the host's world)
    if acts.take(Act::Back) {
        open.0 = false;
        selected.joining = false;
        return;
    }
    // One by one, in the order they were struck: the set of keys that went down this frame has no
    // order, and an address typed quickly on a slow machine came out shuffled.
    let (ctrl, alt) = (keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight, KeyCode::SuperLeft, KeyCode::SuperRight]), keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]));
    let had = (addr.0.clone(), addr.1);
    for k in typed.read().filter(|k| k.state.is_pressed()) {
        if ctrl && !alt {
            if !k.repeat && matches!(&k.logical_key, bevy::input::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("v")) {
                sfx.write(SfxMsg(if paste(&mut addr, &mut note) { Sfx::Click } else { Sfx::Deny }));
            }
            continue;
        }
        // (held down, it eats the rest of the line, as everywhere)
        if k.key_code == KeyCode::Backspace {
            addr.rub_out();
            note.clear();
        }
        // what the keyboard says it wrote; where that is no use (the French have their digits on
        // SHIFT), what is printed on the key elsewhere
        let wrote = k.text.as_deref().and_then(|t| t.chars().find(|c| c.is_ascii_digit() || matches!(c, '.' | ':')));
        let wrote = wrote.or(match k.key_code {
            KeyCode::Digit0 | KeyCode::Numpad0 => Some('0'),
            KeyCode::Digit1 | KeyCode::Numpad1 => Some('1'),
            KeyCode::Digit2 | KeyCode::Numpad2 => Some('2'),
            KeyCode::Digit3 | KeyCode::Numpad3 => Some('3'),
            KeyCode::Digit4 | KeyCode::Numpad4 => Some('4'),
            KeyCode::Digit5 | KeyCode::Numpad5 => Some('5'),
            KeyCode::Digit6 | KeyCode::Numpad6 => Some('6'),
            KeyCode::Digit7 | KeyCode::Numpad7 => Some('7'),
            KeyCode::Digit8 | KeyCode::Numpad8 => Some('8'),
            KeyCode::Digit9 | KeyCode::Numpad9 => Some('9'),
            KeyCode::Period | KeyCode::NumpadDecimal => Some('.'),
            // (a host on another port reads it out behind a colon)
            KeyCode::Semicolon => Some(':'),
            _ => None,
        });
        let Some(wrote) = wrote.filter(|_| !k.repeat) else {
            // (a letter does not go into one, and is told so)
            if !k.repeat && k.text.as_deref().is_some_and(|t| t.chars().any(|c| c.is_alphabetic())) {
                note.say(About::Joining, "Figures and dots only. It is an address, not a name.");
                sfx.write(SfxMsg(Sfx::Deny));
            }
            continue;
        };
        note.clear();
        addr.write(wrote);
    }
    // (who writes does not point: ENTER behind an address is CONNECT, wherever the arrows were)
    if (&had.0, had.1) != (&addr.0, addr.1) {
        finger.put_down();
    }
    if acts.take(Act::Big) {
        let on = try_join(&mut commands, &channels, &addr.0, selected.character, &mut note, &mut open, *role, &mut save);
        sfx.write(SfxMsg(if on { Sfx::Click } else { Sfx::Deny }));
    }
}
