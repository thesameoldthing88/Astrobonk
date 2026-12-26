//! The panels over a live run: the hand of cards (level-up, shrine, moai, microwave, cache),
//! the chest, Shady Guy's coat, and pause.
//!
//! Every system here is two halves. The first lays the panel out, from the kit and from
//! `cards.rs`; the second reads the keys and the clicks and does what they do. The second half
//! does not wait for the first to finish: a card can be picked while it is still in the air. Only
//! for the blink it takes to see that there are cards at all (`BLINK`) is a key not an answer: he
//! was running a moment ago, and his fingers do not know yet. The chest waits until its card has
//! turned (`TURNED`), because the key that takes it is the one that opened the lid.
//!
//! None of them takes its page down. It is over when the phase, or the lid, says so, whoever said
//! it, and [`clear_away`] has it off the glass in that same frame. And one that is laid out again
//! (a card banished, something sold, an assist switched on) is whole and in its place from its
//! first frame: anything less is a blink.
//!
//! In a squad nothing stands still behind any of them, and they say so (`hurry`); whoever goes
//! down over one is let go of it (`interact::let_go`). What would end a run asks first ([`ask`]).

use super::caps::Does;
use super::cards::{self, CardSpec, Fate, Home, Laid};
use super::kit::{self, column, commas, row, Kit, Large, Motion, Nest, Script, Sticker, Tape, CREAM, GOLD, INK, PINK, SHEET_PAD, SKY, VIOLET};
use super::finger::{Finger, First};
use super::patches::{Patch, Sign};
use super::*;
use crate::content::Rarity;
use crate::input::{Act, Acts};
use crate::interact::{ChestPanel, Gift, Interactable, ShopPanel, Use};
use crate::messages::{BannerMsg, Sfx, SfxMsg};
use crate::net::NetRole;
use crate::player::PlayerId;
use crate::run::{item_available, roll_upgrades, ChoicePanel, PlayerState, RefreshPrice, RunPhase, RunResult, RunState, UpgradeOption};
use crate::save::MetaSave;
use crate::voice::{Control, Who};
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;

#[derive(Component)]
pub struct ChoiceRoot;
#[derive(Component)]
pub struct ChoiceCard(pub usize);
#[derive(Component)]
pub struct RefreshBtn;
#[derive(Component)]
pub struct BanishBtn;
#[derive(Component)]
pub struct SkipBtn;

#[derive(Component)]
pub struct ChestRoot;
#[derive(Component)]
pub struct ChestTake;
#[derive(Component)]
pub struct ChestLeave;

#[derive(Component)]
pub struct ShopRoot;
#[derive(Component)]
pub struct ShopBuy(pub usize);
#[derive(Component)]
pub struct ShopClose;

#[derive(Component)]
pub struct PauseRoot;
#[derive(Component)]
pub struct ResumeBtn;
#[derive(Component)]
pub struct AbandonBtn;
#[derive(Component)]
pub struct PauseSettingsBtn;
/// Co-op only: LEAVE SESSION on a client, END SESSION on the host.
#[derive(Component)]
pub struct LeaveSessionBtn;

/// Gap between cards, UI px.
const CARD_GAP: f32 = 18.0;
/// One card after another, seconds.
const DEAL_STEP: f32 = 0.075;
/// Real seconds a new hand lies there before it can be answered.
const BLINK: f32 = 0.3;
/// ...and what came out of a chest, which has to turn over first. Whoever hits E twice over a lid
/// has not decided anything yet, and it can be something cursed.
const TURNED: f32 = 0.5;
/// What a card panel says in a squad, where nothing stands still behind it.
const NOT_WAITING: &str = "THEY ARE NOT WAITING";

/// What the hand on screen still owes the eye. The input knows what just happened to it, the
/// layout only what it holds now.
#[derive(Resource, Default)]
pub struct Hand {
    /// Deal it, card backs and all, rather than lay it out again as it was.
    fresh: bool,
    /// When that was, in real seconds.
    dealt: f32,
}

impl Hand {
    /// He has had the time to see it.
    fn seen(&self, now: f32) -> bool {
        !self.fresh && now - self.dealt >= BLINK
    }
}

/// Where a card is and how big it is drawn, for the copy of it that is stamped.
type Placed<'w, 's, M> = Query<'w, 's, (&'static M, &'static CardSpec, &'static UiGlobalTransform, &'static ComputedNode)>;

fn whereabouts(at: &UiGlobalTransform, node: &ComputedNode) -> (Vec2, f32) {
    let (size, _, mid) = at.to_scale_angle_translation();
    (mid * node.inverse_scale_factor, size.x)
}

/// A strip that ends something. Pressed, it only asks ([`ask`]); the one that turns up over it is
/// the one that means it.
#[derive(Component)]
pub struct AskBtn;

/// ...with the button in it, and until when it is up, in real seconds.
#[derive(Component)]
pub struct Sure(pub f32);

/// How long the question stands. (A finger that asked it is taken to the answer.)
const ASKING: f32 = 6.0;

#[allow(clippy::type_complexity)]
pub fn ask(
    time: Res<Time<Real>>,
    asks: Query<(Entity, Ref<Interaction>, &ChildOf), With<AskBtn>>,
    answers: Query<(Entity, &ChildOf), Or<(With<AbandonBtn>, With<LeaveSessionBtn>)>>,
    mut sure: Query<(Entity, &ChildOf, &mut Sure, &mut Node, &mut Motion)>,
    mut finger: ResMut<Finger>,
    (mut acts, settings): (ResMut<Acts>, Res<super::settings::SettingsOpen>),
) {
    let (now, then) = (time.elapsed_secs(), time.elapsed_secs() - time.delta_secs());
    // (BACK is a no: the question goes, and the page stays)
    let no = !settings.0 && sure.iter().any(|(_, _, s, ..)| now < s.0) && acts.take(Act::Back);
    let which = asks.iter().find(|(_, i, _)| i.is_changed() && **i == Interaction::Pressed).map(|(.., at)| at.parent());
    for (e, at, mut s, mut n, mut m) in &mut sure {
        if no && now < s.0 {
            s.0 = now;
        }
        // what the finger is taken to, and back from when nobody has said yes
        let ends = asks.iter().find(|(.., p)| p.parent() == at.parent()).map(|a| a.0).zip(answers.iter().find(|(_, p)| p.parent() == e).map(|a| a.0));
        let up = |t: f32| t < s.0;
        let read = |t: f32| up(t) && s.0 - t < ASKING - super::finger::SETTLE;
        match ends {
            Some((asks, answer)) if read(now) && !read(then) => finger.lead(asks, answer),
            Some((asks, answer)) if up(then) && !up(now) => finger.lead(answer, asks),
            _ => {}
        }
        if let Some(which) = which {
            // (one question at a time)
            s.0 = if at.parent() == which { now + ASKING } else { 0.0 };
            m.replay();
        }
        let d = if now < s.0 { Display::Flex } else { Display::None };
        if n.display != d {
            n.display = d;
        }
    }
}

/// The dark that comes up behind a panel; there already if the panel was.
fn backdrop(alpha: f32, fresh: bool) -> impl Bundle {
    (run_overlay_root(), BackgroundColor(INK.with_alpha(if fresh { 0.0 } else { alpha })), kit::Dim(alpha))
}

/// What he wrote beside the words over a panel (`hud::keep_panels_clear_of_hud` takes it down).
#[derive(Component)]
pub struct Remark;

/// The words over a panel: big lettering, a picture if there is one, a strip of tape under it
/// and what Milo wrote in the margin.
struct Heading<'a> {
    patch: Option<Patch>,
    words: &'a str,
    color: Color,
    tape: Option<(Tape, String)>,
    note: &'a str,
    fresh: bool,
}

fn heading(p: &mut Nest, kit: &Kit, h: Heading) {
    let arrive = |delay: f32| if h.fresh { Motion::pop(delay) } else { Motion::default() };
    // (over the light a good card throws; and with room under it for a card that comes up to meet
    // the finger, with the line that is drawn round it)
    let under = Val::Px(if h.tape.is_some() { 15.0 } else { 5.0 });
    p.spawn((Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, margin: UiRect::bottom(under), ..row(12.0) }, ZIndex(1))).with_children(|p| {
        if let Some(patch) = h.patch {
            p.spawn((kit.patch(patch, 78.0), arrive(0.0).leaning(-0.08)));
        }
        p.spawn(Node { align_items: AlignItems::Center, ..column(0.0) }).with_children(|p| {
            p.spawn((Sticker::new(h.words, 46.0, h.color), arrive(0.0)));
            if let Some((tape, words)) = &h.tape {
                p.spawn(Node { margin: UiRect::top(Val::Px(-4.0)), ..default() }).with_children(|p| {
                    kit.tape(p, *tape, words, 16.0, 0.0).insert(arrive(0.05).leaning(-0.02));
                });
            }
        });
        if !h.note.is_empty() {
            // off to the side: it is a remark, not an instruction
            p.spawn((
                (super::Taken, Remark),
                Node { position_type: PositionType::Absolute, left: Val::Percent(100.0), top: Val::Px(-6.0), width: Val::Px(208.0), margin: UiRect::left(Val::Px(26.0)), ..default() },
                if h.fresh { Motion::slap(0.045, 0.34) } else { Motion::tilted(0.045) },
            ))
            .with_children(|p| {
                p.spawn(kit.paper(Node { padding: UiRect { left: Val::Px(14.0), right: Val::Px(17.0), top: Val::Px(9.0), bottom: Val::Px(13.0) }, ..default() })).with_children(|p| {
                    let (note, wide) = kit.typeset(Script::Hand, h.note, 18.0, 177.0);
                    p.spawn((kit.scrawl(note, 18.0), Node { max_width: wide, ..default() }));
                });
            });
        }
    });
}

/// What a hand of cards says under its name where the world runs on without him.
fn hurry(role: &NetRole) -> Option<(Tape, String)> {
    role.is_networked().then(|| (Tape::Pink, NOT_WAITING.into()))
}

/// A small count after the word on a button.
fn count(p: &mut Nest, kit: &Kit, words: &str, patch: Option<Patch>) {
    p.spawn((Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(1.0)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..row(3.0) }, BackgroundColor(INK.with_alpha(0.72)))).with_children(|p| {
        p.spawn((Text::new(words), kit.font(&kit.display, 14.0), TextColor(CREAM), TextLayout::new_with_no_wrap()));
        if let Some(patch) = patch {
            p.spawn(kit.patch(patch, 20.0));
        }
    });
}

/// What he has written next to a level-up. Picked by the level, so a hand laid out again says
/// the same thing.
const NOTES: [&str; 12] = [
    "pick one. no, just the one.",
    "read them first this time.",
    "you can always be MORE wrench.",
    "if in doubt: borgar.",
    "future me says thanks.",
    "close your eyes and point. no. open them.",
    "whatever is shiniest.",
    "he'd take the slow one. he always does.",
    "mission control says option 2. mission control is a recording.",
    "none of these are a ride home. I checked.",
    "I had a system for this. lost it.",
    "do not pick the one that hums.",
];

/// What he thinks of what is in the lunch box (`lunch`), hand by hand.
const LUNCH: [&str; 6] = [
    "it's still warm. HOW is it still warm.",
    "she cut the crusts off.",
    "a library book. that's not lunch.",
    "another one. I'm not that hungry.",
    "these are due back on tuesday.",
    "and there's always something at the bottom.",
];

/// How a hand that is not a level-up is announced: its picture, its colour, and a remark.
fn occasion(title: &str) -> (Option<Patch>, Color, &'static str) {
    let (sign, color, note) = match title {
        t if t.contains("MOAI") => (Sign::Moai, CREAM, "it said \"hm\". I think that's good."),
        t if t.contains("SHRINE") => (Sign::Shrine, SKY, "it hums if you touch it. (I touched it.)"),
        t if t.contains("MICROWAVE") => (Sign::Microwave, VIOLET, "one goes in, two come out. do NOT put soup in."),
        t if t.contains("CACHE") => (Sign::Cache, GOLD, "it was sitting on this the whole time."),
        t if t.contains("LUNCH") => {
            let n = t.bytes().find(u8::is_ascii_digit).map_or(0, |d| (d - b'1') as usize);
            (Sign::Lunch, PINK, LUNCH[n % LUNCH.len()])
        }
        t if t.contains("HIS CHEST") => (Sign::Cache, GOLD, "he won't be needing it."),
        _ => return (None, GOLD, ""),
    };
    (Some(Patch::Sign(sign)), color, note)
}

/// Whether there is a hand of cards to be up.
fn dealt(phase: &RunPhase, hand: &ChoicePanel) -> bool {
    *phase == RunPhase::LevelUp || (*phase == RunPhase::Modal && !hand.options.is_empty())
}

/// A page is off the glass in the frame it is over, whoever says so, and not a frame later: the
/// strip and the tray are back in their places by then, and would lie across it for a picture.
#[allow(clippy::type_complexity)]
pub fn clear_away(
    mut commands: Commands,
    (phase, hand, chest, shop): (Res<RunPhase>, Res<ChoicePanel>, Res<ChestPanel>, Res<ShopPanel>),
    q: Query<(Entity, Has<ChoiceRoot>, Has<ChestRoot>, Has<ShopRoot>), Or<(With<ChoiceRoot>, With<ChestRoot>, With<ShopRoot>, With<PauseRoot>)>>,
) {
    for (page, cards, loot, goods) in &q {
        let up = match () {
            _ if cards => dealt(&phase, &hand),
            _ if loot => chest.open,
            _ if goods => shop.open,
            // (above all not over the death beat after ABANDON RUN: M19)
            _ => *phase == RunPhase::Paused,
        };
        if !up {
            commands.entity(page).despawn();
        }
    }
}

/// (Re)build the choice panel whenever its contents change.
#[allow(clippy::too_many_arguments)]
pub fn sync_choice_panel(
    mut commands: Commands,
    phase: Res<RunPhase>,
    panel: Res<ChoicePanel>,
    q_run: Query<&PlayerState, With<crate::player::LocalPlayer>>,
    q_root: Query<Entity, With<ChoiceRoot>>,
    save: Res<MetaSave>,
    global: Res<RunState>,
    (kit, role): (Res<Kit>, Res<NetRole>),
    mut hand: ResMut<Hand>,
    fit: Res<super::LastFit>,
    time: Res<Time<Real>>,
) {
    let palette = save.accessibility.palette;
    if !dealt(&phase, &panel) || (!panel.is_changed() && !q_root.is_empty()) {
        return;
    }
    let Ok(run) = q_run.single() else { return };
    let first = q_root.is_empty();
    let fresh = std::mem::take(&mut hand.fresh) || first;
    if fresh {
        hand.dealt = time.elapsed_secs();
    }
    for e in &q_root {
        commands.entity(e).despawn();
    }

    commands.spawn((ChoiceRoot, backdrop(0.56, first), GlobalZIndex(10))).with_children(|overlay| {
        overlay.spawn(fit_column((!first).then_some(fit.0))).with_children(|root| {
            let (patch, color, note) = if panel.is_levelup { (None, GOLD, NOTES[run.hand_level() as usize % NOTES.len()]) } else { occasion(&panel.title) };
            heading(
                root,
                &kit,
                if panel.banishing {
                    Heading { patch: None, words: &panel.title, color: PINK, tape: Some((Tape::Pink, "PICK ONE TO BANISH".into())), note: "they know.", fresh }
                } else {
                    Heading { patch, words: &panel.title, color, tape: hurry(&role), note, fresh }
                },
            );

            let cards: Vec<(CardSpec, Laid)> = panel
                .options
                .iter()
                .enumerate()
                .map(|(i, opt)| {
                    let laid = Laid { at: fresh.then_some(0.03 + DEAL_STEP * i as f32), key: Some(Act::Card(i as u8)), doomed: panel.banishing, ..default() };
                    (CardSpec::of(opt, run, &save, global.greed_stacks), laid)
                })
                .collect();
            cards::deal(root, &kit, palette, CARD_GAP, &cards, |i, e| {
                e.insert(ChoiceCard(i));
                if i == (cards.len() - 1) / 2 {
                    e.insert(First::default());
                }
            });

            if panel.is_levelup {
                // Labels state the §3 economy outright: what a Refresh costs RIGHT NOW,
                // charges left, and exactly what a Skip pays.
                let gold = Some(Patch::Sign(Sign::Gold));
                let (rtape, rcount, rpatch) = match run.refresh_price() {
                    RefreshPrice::Free if run.level_reroll => (Tape::Sky, "FREE".to_string(), None),
                    RefreshPrice::Free => (Tape::Sky, format!("{} FREE", run.refreshes), None),
                    RefreshPrice::Gold(c) => (if run.gold >= c { Tape::Sky } else { Tape::Dull }, commas(c as i64), gold),
                };
                let can_banish = run.banishes > 0 || panel.banishing;
                let (skip_gold, _) = run.skip_reward();
                root.spawn(Node { justify_content: JustifyContent::Center, margin: UiRect::top(Val::Px(8.0)), ..row(12.0) }).with_children(|p| {
                    kit.button_with(p, rtape, Some(Act::Again), "REFRESH", 20.0, |p| count(p, &kit, &rcount, rpatch)).insert(RefreshBtn);
                    if panel.banishing {
                        kit.button(p, Tape::Pink, Some(Act::Ban), "NEVER MIND", 20.0).insert(BanishBtn);
                    } else {
                        kit.button_with(p, if can_banish { Tape::Pink } else { Tape::Dull }, Some(Act::Ban), "BANISH", 20.0, |p| count(p, &kit, &run.banishes.to_string(), None)).insert(BanishBtn);
                    }
                    kit.button_with(p, Tape::Cream, Some(Act::Skip), "SKIP", 20.0, |p| {
                        count(p, &kit, &format!("+{}", commas(skip_gold as i64)), gold);
                        count(p, &kit, "+XP", None);
                    })
                    .insert(SkipBtn);
                    p.spawn((Node { margin: UiRect::left(Val::Px(6.0)), align_items: AlignItems::Center, ..row(4.0) }, table::evolutions())).with_children(|p| {
                        p.spawn(kit.patch(Patch::Sign(Sign::Evolution), 28.0));
                        let (used, cap) = (run.evolutions_used(), run.evo_cap());
                        // (said here, once: the cards keep quiet about it from now on)
                        p.spawn(Sticker::small(format!("evolved {used} of {cap}{}", if used >= cap { "\nno more this run" } else { "" }), 14.0, CREAM));
                    });
                });
            }
        });
    });
}

/// Handle clicks + number keys on the choice panel.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn choice_input(
    mut commands: Commands,
    mut acts: ResMut<Acts>,
    cards: Query<(&Interaction, &ChoiceCard), Changed<Interaction>>,
    (refresh, banish, skip): (
        Query<&Interaction, (Changed<Interaction>, With<RefreshBtn>)>,
        Query<&Interaction, (Changed<Interaction>, With<BanishBtn>)>,
        Query<&Interaction, (Changed<Interaction>, With<SkipBtn>)>,
    ),
    mut panel: ResMut<ChoicePanel>,
    mut q_run: Query<&mut PlayerState, With<crate::player::LocalPlayer>>,
    mut global: ResMut<RunState>,
    save: Res<MetaSave>,
    mut phase: ResMut<RunPhase>,
    mut sfx: MessageWriter<SfxMsg>,
    mut banners: MessageWriter<BannerMsg>,
    (kit, mut hand, placed): (Res<Kit>, ResMut<Hand>, Placed<ChoiceCard>),
    (time, table, mut finger): (Res<Time<Real>>, Query<(), With<ChoiceRoot>>, ResMut<Finger>),
) {
    if !matches!(*phase, RunPhase::LevelUp | RunPhase::Modal) || panel.options.is_empty() {
        return;
    }
    if table.is_empty() || !hand.seen(time.elapsed_secs()) {
        return;
    }
    let Ok(mut run) = q_run.single_mut() else { return };
    // the picture of a card that has been dealt with (`cards::stamp`): it owes nobody anything
    let mut leave = |idx: usize, fate: Fate| {
        if let Some((_, spec, at, node)) = placed.iter().find(|(c, ..)| c.0 == idx) {
            let (at, size) = whereabouts(at, node);
            cards::stamp(&mut commands, &kit, spec, save.accessibility.palette, at, size, fate);
        }
    };

    let mut pick: Option<usize> = None;
    for i in 0..panel.options.len().min(4) {
        if acts.just(Act::Card(i as u8)) {
            pick = Some(i);
        }
    }
    for (interaction, card) in &cards {
        if *interaction == Interaction::Pressed {
            pick = Some(card.0);
        }
    }

    let mut do_refresh = acts.just(Act::Again);
    for i in &refresh {
        if *i == Interaction::Pressed {
            do_refresh = true;
        }
    }
    let mut do_banish = acts.just(Act::Ban) || (panel.banishing && acts.just(Act::Back));
    for i in &banish {
        if *i == Interaction::Pressed {
            do_banish = true;
        }
    }
    // (not S: that is how he walks away from things, and the cards come up while he does)
    let mut do_skip = acts.just(Act::Skip);
    for i in &skip {
        if *i == Interaction::Pressed {
            do_skip = true;
        }
    }

    if panel.is_levelup {
        if do_refresh {
            // Fortuna's reroll for this level, then free refreshes, then rising Gold (§3).
            if run.spend_refresh() {
                let mut rng = rand::thread_rng();
                panel.options = roll_upgrades(&run, &save, &mut rng);
                panel.banishing = false;
                hand.fresh = true;
                sfx.write(SfxMsg(Sfx::Click));
            } else {
                banners.write(BannerMsg("NOT ENOUGH GOLD TO REFRESH".into()));
                sfx.write(SfxMsg(Sfx::Deny));
            }
            return;
        }
        if do_banish {
            // B toggles banish mode, so a misclick costs nothing.
            if panel.banishing || run.banishes > 0 {
                panel.banishing = !panel.banishing;
                if panel.banishing {
                    // (which one: that is asked of the cards)
                    finger.start_over();
                }
                sfx.write(SfxMsg(Sfx::Click));
            } else {
                sfx.write(SfxMsg(Sfx::Deny));
            }
            return;
        }
        if do_skip {
            run.take_skip();
            finish_choice(&mut run, &mut panel, &mut phase, &save, &mut hand);
            finger.start_over();
            acts.spend_all();
            sfx.write(SfxMsg(Sfx::Coin));
            return;
        }
    }

    let Some(idx) = pick else { return };
    if idx >= panel.options.len() {
        return;
    }

    if panel.banishing {
        let opt = panel.options[idx].clone();
        if run.banish(&opt) {
            leave(idx, Fate::Banished);
            panel.options.remove(idx);
            // An emptied hand (more banishes than cards) is dealt afresh, never a softlock.
            if panel.options.is_empty() {
                let mut rng = rand::thread_rng();
                panel.options = roll_upgrades(&run, &save, &mut rng);
                hand.fresh = true;
            }
            sfx.write(SfxMsg(Sfx::Pick));
        } else {
            banners.write(BannerMsg("THAT CARD CAN'T BE BANISHED".into()));
            sfx.write(SfxMsg(Sfx::Deny));
        }
        panel.banishing = false;
        return;
    }

    let opt = panel.options[idx].clone();
    leave(idx, Fate::Kept(if matches!(opt, UpgradeOption::GoldPile(_)) { Home::Pocket } else { Home::Tray }));
    let evolved = run.apply_upgrade(&opt, &save, global.greed_stacks);
    if evolved {
        // Never advanced before, so the "Evolve any weapon" quest could not complete.
        global.evolves += 1;
        // The fanfare (§12 — banner, gold ring, assembly pop, brass sting, white flash,
        // shake, hitstop) is `arsenal`'s: it sees the sheet's weapon turn and plays it on
        // every machine, for whoever evolved.
    } else {
        sfx.write(SfxMsg(Sfx::Pick));
    }
    finish_choice(&mut run, &mut panel, &mut phase, &save, &mut hand);
    finger.start_over();
    acts.spend_all();
}

fn finish_choice(run: &mut PlayerState, panel: &mut ChoicePanel, phase: &mut RunPhase, save: &MetaSave, hand: &mut Hand) {
    // Banish mode belongs to the hand it was armed on. Carried into the next queued hand
    // (B, then Skip) it would turn the player's first click there into a spent charge.
    panel.banishing = false;
    if panel.is_levelup {
        run.pending_levelups = run.pending_levelups.saturating_sub(1);
        if run.pending_levelups > 0 {
            let mut rng = rand::thread_rng();
            run.open_level_hand();
            panel.options = roll_upgrades(run, save, &mut rng);
            panel.title = format!("LEVEL {}", run.hand_level());
            hand.fresh = true;
            return;
        }
    }
    panel.options.clear();
    *phase = RunPhase::Playing;
}

/// Chest reveal panel lifecycle.
///
/// The key that closes a panel, this one or any other, has done its work ([`Acts::spend_all`]).
/// Left where it lies, whoever looks next this frame finds the world running again and a key just
/// pressed: E would open the shop straight back up, ESC would put the pause menu where the chest
/// was (L50), the number would take a card of whatever hand was waiting behind it (L75), and the
/// button that says yes on a pad would jump.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn chest_panel(
    mut commands: Commands,
    mut acts: ResMut<Acts>,
    mut chest: ResMut<ChestPanel>,
    mut q_run: Query<(&PlayerId, &mut PlayerState), With<crate::player::LocalPlayer>>,
    global: Res<RunState>,
    save: Res<MetaSave>,
    mut phase: ResMut<RunPhase>,
    q_root: Query<Entity, With<ChestRoot>>,
    take: Query<&Interaction, (Changed<Interaction>, With<ChestTake>)>,
    leave: Query<&Interaction, (Changed<Interaction>, With<ChestLeave>)>,
    mut uses: MessageWriter<Use>,
    mut sfx: MessageWriter<SfxMsg>,
    (kit, role, time): (Res<Kit>, Res<NetRole>, Res<Time<Real>>),
    placed: Placed<Prize>,
    mut dealt: Local<f32>,
) {
    if !chest.open {
        return;
    }
    let Ok((id, mut run)) = q_run.single_mut() else { return };
    let palette = save.accessibility.palette;
    if q_root.is_empty() {
        let Some((item, grade)) = chest.item else { return };
        *dealt = time.elapsed_secs();
        let cost = chest.cost;
        let changes = facts::changes(&run, &UpgradeOption::NewItem(item, grade), &save, global.greed_stacks);
        let spec = CardSpec::loot(item, grade, &run, changes);
        // said before the card has turned over: it is the face he makes
        let (words, note) = match grade {
            Rarity::Common => ("SOMETHING!", "it was in a chest, so it counts."),
            Rarity::Rare => ("OOH.", "someone packed this on purpose."),
            Rarity::Epic => ("OOOOH.", "who leaves this on a moon?"),
            Rarity::Legendary => ("NO WAY.", "I am telling everyone. (there is no one.)"),
            Rarity::Cursed => ("OH NO.", "it was warm when I picked it up."),
        };
        commands.spawn((ChestRoot, backdrop(0.56, true), GlobalZIndex(10))).with_children(|overlay| {
            overlay.spawn(fit_column(None)).with_children(|root| {
                let color = grade.color(palette).mix(&Color::WHITE, 0.12);
                heading(root, &kit, Heading { patch: Some(Patch::Sign(Sign::Chest)), words, color, tape: hurry(&role), note, fresh: true });
                cards::deal(root, &kit, palette, CARD_GAP, &[(spec, Laid { at: Some(0.05), ..default() })], |_, e| {
                    // the card itself is not a button here: TAKE and LEAVE are
                    e.remove::<(Button, Interaction, kit::Tactile)>().insert(Prize);
                });
                root.spawn(Node { justify_content: JustifyContent::Center, ..row(14.0) }).with_children(|p| {
                    // (1 and 2 do it too, and ENTER takes it)
                    kit.button_with(p, Tape::Mint, Does::Answer(Act::Use, Act::Yes), "TAKE IT", 22.0, |p| {
                        if cost > 0 {
                            count(p, &kit, &format!("-{}", commas(cost as i64)), Some(Patch::Sign(Sign::Gold)));
                        }
                    })
                    .insert((ChestTake, First::default()));
                    kit.button(p, Tape::Cream, Some(Act::Back), "LEAVE IT", 22.0).insert(ChestLeave);
                });
            });
        });
        return;
    }

    let mut do_take = [Act::Card(0), Act::Use, Act::Yes].into_iter().any(|a| acts.just(a)) || acts.start();
    for i in &take {
        if *i == Interaction::Pressed {
            do_take = true;
        }
    }
    do_take &= time.elapsed_secs() - *dealt >= TURNED;
    let mut do_leave = acts.just(Act::Card(1)) || acts.just(Act::Back);
    for i in &leave {
        if *i == Interaction::Pressed {
            do_leave = true;
        }
    }

    if do_take || do_leave {
        acts.spend_all();
    }
    if do_take {
        if chest.take(*id, &mut run, &save, global.greed_stacks, &mut uses) {
            for (_, spec, at, node) in &placed {
                let (at, size) = whereabouts(at, node);
                cards::stamp(&mut commands, &kit, spec, palette, at, size, Fate::Kept(Home::Tray));
            }
            sfx.write(SfxMsg(Sfx::Chest));
        }
        chest.open = false;
        *phase = RunPhase::Playing;
    } else if do_leave {
        chest.open = false;
        *phase = RunPhase::Playing;
        sfx.write(SfxMsg(Sfx::Click));
    }
}

/// Somebody else opened a chest, and this was in it for him. It is his already
/// (`interact::take_shares`): it only has to be seen, over the tray it goes into, in the middle
/// of whatever he is doing.
pub fn show_gifts(
    mut commands: Commands,
    mut gifts: MessageReader<Gift>,
    (global, save, kit, ui): (Res<RunState>, Res<MetaSave>, Res<Kit>, Res<UiScale>),
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut sfx: MessageWriter<SfxMsg>,
) {
    let room = windows.iter().next().map_or(Vec2::new(1280.0, 720.0), |w| Vec2::new(w.width(), w.height())) / ui.0.max(0.01);
    for (n, g) in gifts.read().enumerate() {
        let changes = facts::changes(&g.before, &UpgradeOption::NewItem(g.item, g.grade), &save, global.greed_stacks);
        let spec = CardSpec::loot(g.item, g.grade, &g.before, changes);
        let at = room - Vec2::new(170.0 + 120.0 * n as f32, 250.0);
        cards::gift(&mut commands, &kit, &spec, save.accessibility.palette, at, 0.5);
        sfx.write(SfxMsg(Sfx::Pick));
    }
}

/// The card that came out of the chest.
#[derive(Component)]
pub struct Prize;

/// The words over Shady Guy's hat.
#[derive(Component)]
pub struct Bubble;

/// How those are set.
fn bubble_words(kit: &Kit, words: &str) -> (String, Val) {
    kit.typeset(Script::Hand, words, 20.0, 171.0)
}

/// What Shady Guy mutters when there is nothing to be heard from him.
fn patter(offers: &[(crate::content::items::ItemKind, Rarity, u64, bool)], gold: u64, just_bought: bool) -> &'static str {
    let left: Vec<u64> = offers.iter().filter(|o| !o.3).map(|o| o.2).collect();
    let sold = offers.len() - left.len();
    // which line it is comes from what is in the coat, so he does not change his story
    // every time somebody looks
    let n = offers.iter().map(|o| o.2 as usize + o.0.code() as usize).sum::<usize>();
    let pick = |lines: &[&'static str]| lines[n % lines.len()];
    if left.is_empty() {
        "that's the coat. that was the whole coat."
    } else if just_bought {
        ["no refunds. no names.", "pleasure. we never met.", "good eye. other one's good too."][sold % 3]
    } else if left.iter().all(|p| *p > gold) {
        pick(&["looking's free. touching's extra.", "come back when you jingle.", "that's a lot of gold you don't have."])
    } else {
        pick(&[
            "psst. fell off the back of a comet.",
            "you saw a rock with a hat. say it.",
            "one previous owner. he's fine. probably.",
            "it's all genuine. don't ask genuine what.",
            "for you? same price as for everyone.",
            "cash only. there's no bank here. I checked.",
        ])
    }
}

/// Shady Guy shop panel lifecycle.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn shop_panel(
    mut commands: Commands,
    mut acts: ResMut<Acts>,
    mut shop: ResMut<ShopPanel>,
    mut q_run: Query<&mut PlayerState, With<crate::player::LocalPlayer>>,
    global: Res<RunState>,
    save: Res<MetaSave>,
    mut phase: ResMut<RunPhase>,
    q_root: Query<Entity, With<ShopRoot>>,
    buys: Query<(&Interaction, &ShopBuy), Changed<Interaction>>,
    closes: Query<&Interaction, (Changed<Interaction>, With<ShopClose>)>,
    mut q_inter: Query<&mut Interactable>,
    mut sfx: MessageWriter<SfxMsg>,
    mut rebuild: Local<bool>,
    (kit, fit, control, role): (Res<Kit>, Res<super::LastFit>, Res<Control>, Res<NetRole>),
    (placed, mut bubble): (Placed<ShopBuy>, Query<(&mut Text, &mut Node), With<Bubble>>),
) {
    if !shop.open {
        return;
    }
    let Ok(mut run) = q_run.single_mut() else { return };
    let palette = save.accessibility.palette;
    if q_root.is_empty() || *rebuild {
        let bought = std::mem::take(&mut *rebuild) && !q_root.is_empty();
        for e in &q_root {
            commands.entity(e).despawn();
        }
        let goods: Vec<(CardSpec, Laid)> = shop
            .offers
            .iter()
            .enumerate()
            .map(|(i, (item, grade, price, sold))| {
                let changes = facts::changes(&run, &UpgradeOption::NewItem(*item, *grade), &save, global.greed_stacks);
                // L24, L26: an offer the buyer has capped or banished since the stock was rolled
                // says so, instead of a price that silently refuses
                let why = if run.item_count(*item) >= item.def().max_stacks { "MAXED" } else { "BANISHED" };
                let gone = if *sold { Some("SOLD") } else { (!item_available(&run, *item)).then_some(why) };
                let laid = Laid { at: (!bought).then_some(0.05 + DEAL_STEP * i as f32), key: Some(Act::Card(i as u8)), price: Some((*price, run.gold >= *price)), gone, ..default() };
                (CardSpec::loot(*item, *grade, &run, changes), laid)
            })
            .collect();
        let (says, wide) = bubble_words(&kit, control.words_of(Who::Shady).unwrap_or_else(|| patter(&shop.offers, run.gold, bought)));
        // (the finger starts in the middle of what he can pay for, or else at the way out)
        let mine: Vec<usize> = (0..goods.len()).filter(|i| goods[*i].1.gone.is_none() && goods[*i].1.price.is_some_and(|p| p.1)).collect();
        let first = mine.get(mine.len().saturating_sub(1) / 2).copied();
        commands.spawn((ShopRoot, super::clicks::Opens, backdrop(0.56, !bought), GlobalZIndex(10))).with_children(|overlay| {
            overlay.spawn(fit_column(bought.then_some(fit.0))).with_children(|root| {
                root.spawn(Node { flex_shrink: 0.0, ..row(20.0) }).with_children(|p| {
                    // himself, and what he says
                    p.spawn(Node { width: Val::Px(214.0), align_items: AlignItems::Center, flex_shrink: 0.0, ..column(8.0) }).with_children(|p| {
                        p.spawn((kit.paper(Node { padding: SHEET_PAD, min_height: Val::Px(92.0), justify_content: JustifyContent::Center, ..column(0.0) }), Motion::slap(-0.025, if bought { 0.0 } else { 0.22 }))).with_children(|p| {
                            p.spawn((Bubble, Text::new(says), kit.font(&kit.hand, 20.0), TextColor(INK), TextLayout::new_with_justify(Justify::Center), Node { max_width: wide, ..default() }));
                            // the point of the bubble: a corner of paper, folded out at him
                            p.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Percent(46.0),
                                    bottom: Val::Px(-4.0),
                                    width: Val::Px(20.0),
                                    height: Val::Px(20.0),
                                    border: UiRect { right: Val::Px(3.5), bottom: Val::Px(3.5), ..default() },
                                    border_radius: BorderRadius { bottom_right: Val::Px(4.0), ..default() },
                                    ..default()
                                },
                                BackgroundColor(CREAM),
                                BorderColor::all(INK),
                                UiTransform { rotation: Rot2::radians(0.78), scale: Vec2::new(1.0, 1.0), ..default() },
                            ));
                        });
                        let mut m = if bought { Motion::default() } else { Motion::from(Vec2::new(-260.0, 0.0), 0.02) };
                        m.throb = (0.025, 0.32);
                        if bought {
                            m.punch(0.8);
                        }
                        p.spawn((kit.patch(Patch::Sign(Sign::Vendor), 186.0), Large(Patch::Sign(Sign::Vendor)), m));
                        p.spawn(Node { margin: UiRect::top(Val::Px(-14.0)), ..default() }).with_children(|p| {
                            kit.tape(p, Tape::Violet, "SHADY GUY", 20.0, 0.03);
                        });
                    });
                    cards::deal(p, &kit, palette, CARD_GAP, &goods, |i, e| {
                        // (kept on a card that is gone too: the input knows not to sell it again)
                        if goods[i].1.gone.is_none() {
                            e.insert(ShopBuy(i));
                            if first == Some(i) {
                                e.insert(First::default());
                            }
                        } else {
                            e.remove::<(Button, Interaction, kit::Tactile)>();
                        }
                    });
                });
                root.spawn(Node { margin: UiRect::top(Val::Px(12.0)), justify_content: JustifyContent::Center, ..row(14.0) }).with_children(|p| {
                    p.spawn(row(5.0)).with_children(|p| {
                        p.spawn(kit.patch(Patch::Sign(Sign::Gold), 32.0));
                        p.spawn(Sticker::new(commas(run.gold as i64), 22.0, GOLD));
                    });
                    let mut out = kit.button(p, Tape::Cream, Does::Answer(Act::Use, Act::Back), "WALK AWAY", 22.0);
                    out.insert(ShopClose);
                    if first.is_none() {
                        out.insert(First::default());
                    }
                    if let Some((tape, words)) = hurry(&role) {
                        kit.tape(p, tape, words, 16.0, 0.02);
                    }
                });
            });
        });
        return;
    }

    // the bubble has in it what he is saying, or was last heard to say in here
    if let (Some(words), Ok((mut t, mut n))) = (control.words_of(Who::Shady), bubble.single_mut()) {
        let (words, wide) = bubble_words(&kit, words);
        if t.0 != words {
            n.max_width = wide;
            t.0 = words;
        }
    }

    let mut buy_idx: Option<usize> = None;
    for i in 0..3 {
        if acts.just(Act::Card(i)) {
            buy_idx = Some(i as usize);
        }
    }
    for (interaction, b) in &buys {
        if *interaction == Interaction::Pressed {
            buy_idx = Some(b.0);
        }
    }
    if let Some(i) = buy_idx {
        if i < shop.offers.len() {
            let (item, grade, price, sold) = shop.offers[i];
            // nor what he can no longer be dealt (the stock was rolled before he capped it, or
            // banished it)
            if !sold && run.gold >= price && item_available(&run, item) {
                run.gold -= price;
                run.add_item(item, grade);
                let save_c = save.clone();
                run.recompute_stats(&save_c, global.greed_stacks);
                shop.offers[i].3 = true;
                if let Some(v) = shop.vendor {
                    if let Ok(mut inter) = q_inter.get_mut(v) {
                        if i < inter.stock.len() {
                            inter.stock[i].3 = true;
                        }
                    }
                }
                if let Some((_, spec, at, node)) = placed.iter().find(|(b, ..)| b.0 == i) {
                    let (at, size) = whereabouts(at, node);
                    cards::stamp(&mut commands, &kit, spec, palette, at, size, Fate::Kept(Home::Tray));
                }
                sfx.write(SfxMsg(Sfx::Coin));
                *rebuild = true;
            } else if !sold {
                // (and he has something to say about that: `voice.rs`)
                sfx.write(SfxMsg(Sfx::Deny));
            }
        }
    }

    let mut close = acts.just(Act::Use) || acts.just(Act::Back) || acts.start();
    for i in &closes {
        if *i == Interaction::Pressed {
            close = true;
        }
    }
    if close {
        acts.spend_all();
        shop.open = false;
        *phase = RunPhase::Playing;
        sfx.write(SfxMsg(Sfx::Click));
    }
}

/// Leaving the run strips every modal overlay. The panel systems only run in a run, so
/// they cannot tidy up after it — and a co-op client can be pulled out mid-panel (the host
/// ended the session, or it left from the pause menu) straight onto the main menu.
#[allow(clippy::type_complexity)]
pub fn despawn_panels(
    mut commands: Commands,
    q: Query<Entity, Or<(With<ChoiceRoot>, With<ChestRoot>, With<ShopRoot>, With<PauseRoot>, With<cards::Ghost>)>>,
) {
    for e in &q {
        commands.entity(e).despawn();
    }
}

/// Escape toggles pause; pause menu buttons. What is on the table is `table.rs`.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn pause_panel(
    mut commands: Commands,
    mut acts: ResMut<Acts>,
    mut phase: ResMut<RunPhase>,
    mut run: ResMut<RunState>,
    q_ps: Query<&PlayerState, With<crate::player::LocalPlayer>>,
    mut settings_open: ResMut<crate::ui::settings::SettingsOpen>,
    q_root: Query<Entity, With<PauseRoot>>,
    resume: Query<&Interaction, (Changed<Interaction>, With<ResumeBtn>)>,
    abandon: Query<&Interaction, (Changed<Interaction>, With<AbandonBtn>)>,
    psettings: Query<&Interaction, (Changed<Interaction>, With<PauseSettingsBtn>)>,
    leave: Query<&Interaction, (Changed<Interaction>, With<LeaveSessionBtn>)>,
    (role, mine, squad, gone): (Res<NetRole>, Res<crate::net::MyPlayerId>, super::coop_hud::Squad, Res<crate::input::PadGone>),
    mut leave_out: MessageWriter<crate::net::LeaveSession>,
    mut before: Local<Option<(crate::content::palettes::Palette, crate::save::AssistOptions)>>,
    save_c: Res<crate::save::MetaSave>,
    (kit, columns): (Res<Kit>, Query<(&ChildOf, &UiTransform), With<super::FitToScreen>>),
) {
    // While the settings overlay is up, it owns input (incl. ESC) — don't also resume.
    let shows = (save_c.accessibility.palette, save_c.assist);
    if settings_open.0 {
        before.get_or_insert(shows);
        return;
    }
    // Back from settings, and the menu was there the whole time, under them. But it is a snapshot,
    // and an assist changed in there moves the ASSISTED line and the scaling readout: then it is
    // laid out again, in the same dark and with everything where it lay.
    let was = before.take().filter(|b| *b != shows).and_then(|_| q_root.iter().next());
    for i in &psettings {
        if *i == Interaction::Pressed {
            settings_open.0 = true;
            return;
        }
    }
    match *phase {
        RunPhase::Playing => {
            if acts.take(Act::Pause) {
                *phase = RunPhase::Paused;
            }
        }
        RunPhase::Paused => {
            if q_root.is_empty() || was.is_some() {
                let Ok(ps) = q_ps.single() else { return };
                let fit = was.and_then(|was| columns.iter().find(|(p, _)| p.parent() == was)).map(|(_, tf)| tf.scale.x);
                let mut page = commands.spawn((PauseRoot, super::clicks::Opens, backdrop(0.66, was.is_none()), GlobalZIndex(20)));
                page.with_children(|overlay| {
                    // (whoever is down does not count: the horde is as big as the squad that stands)
                    let (_, mates) = super::coop_hud::squad_view(&role, &mine, &squad);
                    let standing = mates.iter().filter(|m| !m.v.down).count() + usize::from(!ps.dead);
                    overlay.spawn(fit_column(fit)).with_children(|root| table::spread(root, &kit, ps, &run, &save_c, *role, standing, gone.0));
                });
                if let Some(was) = was {
                    page.queue(kit::settled);
                    commands.entity(was).despawn();
                    return;
                }
            }
            let mut do_resume = acts.just(Act::Back) || acts.just(Act::Pause);
            for i in &resume {
                if *i == Interaction::Pressed {
                    do_resume = true;
                }
            }
            if do_resume {
                acts.spend_all();
                *phase = RunPhase::Playing;
            }
            for i in &abandon {
                if *i == Interaction::Pressed {
                    run.result = Some(RunResult::Abandoned);
                    *phase = RunPhase::Dead;
                }
            }
            for i in &leave {
                if *i == Interaction::Pressed {
                    leave_out.write(crate::net::LeaveSession);
                }
            }
        }
        _ => {}
    }
}
