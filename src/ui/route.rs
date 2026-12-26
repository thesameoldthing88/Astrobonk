//! WHERE TO: the worlds themselves (`crate::worlds`), turning, on the way home as he drew it.
//!
//! The line is dashes, laid one after another when the page opens, gold as far as he has got.
//! It goes past the last world anybody has charted, through one nobody has, and ends in a small
//! green dot.
//!
//! What a click does, and a key, is `menus::planet_select_input`; what is open is what the save
//! says (`MetaSave::is_open`): a world when a quest has charted it, a tier when the one before it
//! has been cleared. Whatever is not open says what would open it. A tier is where the road ends:
//! the line under the buttons follows the gold one ([`redeal`]), and what he has never seen is
//! covered up on it, as it is everywhere else on the page.

use super::finger::First;
use super::front::{chalk, heading, hosting_slip, page};
use super::kit::{column, hex, row, Kit, Motion, Nest, Tape, Tip, CREAM, FADED, GOLD, INK, SHEET_PAD};
use super::menus::{BackBtn, CoopNote, MenuRoot, PlanetCard, Selected};
use super::patches::{Patch, Sign};
use super::scraps::Scraps;
use super::FitToScreen;
use crate::content::planets::PlanetKind;
use crate::input::Act;
use crate::net::NetRole;
use crate::save::MetaSave;
use crate::worlds::{Globes, ROOM};
use bevy::prelude::*;

/// The page is laid out on this.
const PAGE: Vec2 = Vec2::new(1240.0, 690.0);
const HOME: Vec2 = Vec2::new(1172.0, 104.0);
const GREEN: Color = hex(0x7DF08E);

/// A world on the page: where its middle is, and how many units it is across.
struct Stop {
    kind: PlanetKind,
    at: Vec2,
    wide: f32,
}

const STOPS: [Stop; 3] = [
    Stop { kind: PlanetKind::Moon, at: Vec2::new(226.0, 306.0), wide: 292.0 },
    Stop { kind: PlanetKind::Mars, at: Vec2::new(640.0, 262.0), wide: 246.0 },
    Stop { kind: PlanetKind::DarkMoon, at: Vec2::new(972.0, 372.0), wide: 172.0 },
];

/// Points on his line. (It does not go straight. He was on a rock at the time.)
fn way() -> Vec<Vec2> {
    let via = [
        Vec2::new(-70.0, 470.0),
        Vec2::new(40.0, 420.0),
        STOPS[0].at,
        Vec2::new(432.0, 178.0),
        STOPS[1].at,
        Vec2::new(812.0, 340.0),
        STOPS[2].at,
        Vec2::new(1108.0, 300.0),
        HOME,
    ];
    let mut out = Vec::new();
    for i in 0..via.len() - 1 {
        let p = |k: isize| via[(i as isize + k).clamp(0, via.len() as isize - 1) as usize];
        let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
        for j in 0..40 {
            let t = j as f32 / 40.0;
            out.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    out.push(HOME);
    out
}

pub fn spawn_planet_select(mut commands: Commands, save: Res<MetaSave>, selected: Res<Selected>, role: Res<NetRole>, note: Res<CoopNote>, kit: Res<Kit>, scraps: Res<Scraps>, globes: Res<Globes>) {
    let been = |k: PlanetKind| save.counters.cleared.iter().any(|c| c.0 == k);
    let met = STOPS.map(|s| seen(&save, s.kind));
    let reached = if met[2] { 3 } else if been(PlanetKind::Mars) || save.counters.cleared.contains(&(PlanetKind::Moon, 2)) { 2 } else if been(PlanetKind::Moon) { 1 } else { 0 };
    commands.spawn((MenuRoot, Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, padding: UiRect::all(Val::Px(8.0)), ..page() })).with_children(|p| {
        // (what is fitted is one thing, the page: everything on it is where he put it)
        p.spawn((FitToScreen::Menu, Visibility::Hidden, Node { flex_shrink: 0.0, ..default() })).with_children(|p| {
            p.spawn(Node { width: Val::Px(PAGE.x), height: Val::Px(PAGE.y), flex_shrink: 0.0, ..default() }).with_children(|p| {
            line(p, reached);
            home(p, &kit, &scraps);
            for (i, s) in STOPS.iter().enumerate() {
                world(p, &kit, &globes, s, i, met[i]);
            }
            for (s, met) in STOPS.iter().zip(met) {
                if s.kind == PlanetKind::DarkMoon {
                    uncharted(p, &kit, s, met);
                } else {
                    label(p, &kit, &scraps, &save, &selected, s, met);
                }
            }
            p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(4.0), top: Val::Px(2.0), align_items: AlignItems::Center, ..row(18.0) }).with_children(|p| {
                heading(p, &kit, Tape::Sky, "WHERE TO");
                p.spawn((chalk(&kit, "it is not far. it is just a lot of it.", 20.0), Motion::from(Vec2::new(-40.0, 0.0), 0.06)));
            });
            p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(4.0), bottom: Val::Px(2.0), ..default() }).with_children(|p| {
                kit.button(p, Tape::Ink, Some(Act::Back), "BACK", 19.0).insert(BackBtn);
            });
            hosting_slip(p, &kit, &role, &note, UiRect { right: Val::Px(0.0), bottom: Val::Px(0.0), ..UiRect::AUTO });
            });
        });
    });
}

/// Whether he has heard of it: it has been charted, or he has been through it. (The last one is
/// seen from the third tier of the first.)
fn seen(save: &MetaSave, k: PlanetKind) -> bool {
    match k {
        PlanetKind::DarkMoon => save.counters.cleared.contains(&(PlanetKind::Moon, 3)),
        k => save.is_open(k, 1),
    }
}

fn line(p: &mut Nest, reached: usize) {
    /// From the start of one dash to the start of the next, and how long it is.
    const DASH: (f32, f32) = (19.0, 11.0);
    let pts = way();
    let (mut run, mut next, mut n) = (0.0, 0.0, 0);
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let long = a.distance(b);
        while next <= run + long && long > 0.0 {
            let c = a.lerp(b, (next - run) / long);
            next += DASH.0;
            // (behind a world, or where the last word of it is written)
            let hidden = STOPS.iter().any(|s| c.distance(s.at) < s.wide * 0.5 + 9.0) || c.distance(HOME) < 32.0 || (c.x > HOME.x - 44.0 && c.y < HOME.y + 62.0);
            if hidden {
                continue;
            }
            // gold as far as he has got
            let leg = STOPS.iter().filter(|s| c.x > s.at.x).count();
            let done = leg < reached || (leg == 0);
            let turn = (b - a).to_angle();
            p.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(c.x - DASH.1 * 0.5), top: Val::Px(c.y - 2.5), width: Val::Px(DASH.1), height: Val::Px(5.0), border_radius: BorderRadius::all(Val::Px(2.5)), ..default() },
                BackgroundColor(if done { GOLD } else { CREAM.with_alpha(0.72) }),
                Outline { width: Val::Px(1.6), offset: Val::Px(0.0), color: INK.with_alpha(0.75) },
                Motion::pop(0.05 + 0.007 * n as f32).leaning(turn),
            ));
            n += 1;
        }
        run += long;
    }
}

fn home(p: &mut Nest, kit: &Kit, scraps: &Scraps) {
    let spot = |at: Vec2, size: Vec2| Node { position_type: PositionType::Absolute, left: Val::Px(at.x - size.x * 0.5), top: Val::Px(at.y - size.y * 0.5), width: Val::Px(size.x), height: Val::Px(size.y), ..default() };
    p.spawn((spot(HOME, Vec2::splat(92.0)), kit.picture(&kit.glow, GREEN.with_alpha(0.55)), Motion::pop(0.5).throbbing(0.16, 0.32)));
    p.spawn((Node { border_radius: BorderRadius::MAX, ..spot(HOME, Vec2::splat(14.0)) }, BackgroundColor(GREEN), Outline { width: Val::Px(2.0), offset: Val::Px(0.0), color: INK }, Motion::pop(0.5)));
    p.spawn((spot(HOME, Vec2::new(86.0, 46.0)), kit.picture(&scraps.ring, CREAM.with_alpha(0.9)), Motion::pop(0.62).leaning(-0.10)));
    p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(HOME.x - 30.0), top: Val::Px(HOME.y + 20.0), ..default() }, Motion::pop(0.70).leaning(-0.05))).with_children(|p| {
        p.spawn(chalk(kit, "home", 30.0));
    });
}

/// The picture of one of them on the page.
#[derive(Component)]
pub struct WorldPicture(usize);

fn world(p: &mut Nest, kit: &Kit, globes: &Globes, s: &Stop, i: usize, met: bool) {
    let halo = match s.kind {
        PlanetKind::Moon => hex(0x59E0C8),
        PlanetKind::Mars => hex(0xFFC07A),
        PlanetKind::DarkMoon => hex(0x9B7BFF),
    };
    let wide = s.wide * ROOM;
    let spot = |wide: f32| Node { position_type: PositionType::Absolute, left: Val::Px(s.at.x - wide * 0.5), top: Val::Px(s.at.y - wide * 0.5), width: Val::Px(wide), height: Val::Px(wide), ..default() };
    let late = 0.10 + 0.09 * i as f32;
    p.spawn((spot(s.wide * 1.95), kit.picture(&kit.glow, halo.with_alpha(if met { 0.42 } else { 0.16 })), Motion::pop(late)));
    // (what has not been charted is a shape in front of the stars)
    let tint = if met { Color::WHITE } else { Color::srgb(0.045, 0.045, 0.12) };
    let mut e = p.spawn((WorldPicture(i), spot(wide), kit.picture(&globes.pictures[i], tint), Motion::pop(late), Interaction::default()));
    if !met {
        e.with_children(|p| {
            p.spawn(Node { width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|p| {
                if s.kind == PlanetKind::DarkMoon {
                    p.spawn((Text::new("?"), kit.font(&kit.display, 64.0), TextColor(CREAM.with_alpha(0.5))));
                } else {
                    p.spawn(kit.patch(Patch::Sign(Sign::Lock), 74.0));
                }
            });
        });
    }
}

/// Whichever is pointed at goes round a little faster, or has one of its tiers pointed at.
pub(super) fn eager(q: Query<(&Interaction, &WorldPicture)>, tiers: Query<(&Interaction, &PlanetCard)>, mut globes: ResMut<Globes>) {
    for (i, w) in &q {
        let on = *i != Interaction::None || tiers.iter().any(|(i, c)| *i != Interaction::None && c.0 == STOPS[w.0].kind);
        if globes.eager[w.0] != on {
            globes.eager[w.0] = on;
        }
    }
}

/// The paper under a world: what it is, and how deep he means to go.
#[allow(clippy::too_many_arguments)]
fn label(p: &mut Nest, kit: &Kit, scraps: &Scraps, save: &MetaSave, selected: &Selected, s: &Stop, met: bool) {
    let d = s.kind.def();
    let top = s.at.y + s.wide * 0.5 - 14.0;
    // (as wide as what is on it, or the two of them would lie on each other)
    let wide = if PlanetKind::max_tier(s.kind) > 1 { 424.0 } else { 372.0 };
    p.spawn((
        super::Taken,
        kit.paper(Node { position_type: PositionType::Absolute, left: Val::Px(s.at.x - wide * 0.5), top: Val::Px(top), width: Val::Px(wide), padding: UiRect { top: Val::Px(26.0), ..SHEET_PAD }, align_items: AlignItems::Stretch, ..column(13.0) }),
        Motion::from(Vec2::new(0.0, 360.0), 0.12).leaning(if s.kind == PlanetKind::Moon { -0.010 } else { 0.012 }),
    ))
    .with_children(|p| {
        p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(0.0), right: Val::Px(0.0), top: Val::Px(-17.0), justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
            // (it is on every list of things to do: there is no making a secret of it)
            kit.tape(p, if met { Tape::Gold } else { Tape::Dull }, d.name, 24.0, -0.03);
        });
        // held down, or it would be off
        p.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(6.0), top: Val::Px(-12.0), width: Val::Px(36.0), height: Val::Px(36.0), ..default() }, kit.picture(&scraps.pin, Color::WHITE)));
        if !met {
            p.spawn(Node { justify_content: JustifyContent::Center, ..row(0.0) }).with_children(|p| {
                p.spawn((kit.print("Not charted yet. Clear tier 2 of THE MOON.", 15.0, INK), TextLayout::new_with_justify(Justify::Center)));
            });
            return;
        }
        p.spawn((kit.print(d.desc, 14.0, FADED), TextLayout::new_with_justify(Justify::Center)));
        p.spawn((Depths(s.kind), Node { align_items: AlignItems::Center, ..column(9.0) })).with_children(|p| depths(p, kit, save, selected, s.kind));
    });
}

/// How deep into a world one can go, and how far that is.
#[derive(Component)]
pub struct Depths(PlanetKind);

/// The gold button has been moved.
pub(super) fn redeal(mut commands: Commands, selected: Res<Selected>, save: Res<MetaSave>, kit: Res<Kit>, rows: Query<(Entity, &Depths)>, mut was: Local<Option<(PlanetKind, u32)>>) {
    let now = (selected.planet, selected.tier);
    let moved = was.replace(now).is_some_and(|w| w != now);
    for (e, d) in rows.iter().filter(|_| moved) {
        commands.entity(e).despawn_related::<Children>().with_children(|p| depths(p, &kit, &save, &selected, d.0));
    }
}

fn depths(p: &mut Nest, kit: &Kit, save: &MetaSave, selected: &Selected, kind: PlanetKind) {
    let deepest = PlanetKind::max_tier(kind);
    p.spawn(Node { justify_content: JustifyContent::Center, align_items: AlignItems::FlexStart, ..row(9.0) }).with_children(|p| {
        for tier in 1..=deepest {
            let done = save.counters.cleared.contains(&(kind, tier));
            if !save.is_open(kind, tier) {
                let body = "A tier is one world further before the run is won, and everything on the way hits harder.";
                p.spawn((Node { align_items: AlignItems::Center, ..column(2.0) }, Interaction::default(), Tip { head: format!("Tier {tier}"), body: body.into(), aside: format!("tier {} first.", tier - 1) })).with_children(|p| {
                    kit.tape(p, Tape::Dull, format!("TIER {tier}"), 15.0, 0.0).with_children(|p| {
                        p.spawn((kit.patch_image(Patch::Sign(Sign::Lock)), Node { width: Val::Px(22.0), height: Val::Px(22.0), margin: UiRect { left: Val::Px(6.0), top: Val::Px(-4.0), bottom: Val::Px(-4.0), ..default() }, ..default() }));
                    });
                    p.spawn(kit.print(format!("clear tier {}", tier - 1), 13.0, FADED));
                });
                continue;
            }
            let next = (selected.planet, selected.tier) == (kind, tier);
            let tape = if next { Tape::Gold } else { Tape::Mint };
            let mut e = kit.button_with(p, tape, next.then_some(Act::Big), format!("TIER {tier}"), if next { 18.5 } else { 16.0 }, |p| {
                if done {
                    p.spawn((kit.patch_image(Patch::Sign(Sign::Flag)), Node { width: Val::Px(21.0), height: Val::Px(21.0), margin: UiRect { left: Val::Px(-3.0), right: Val::Px(-4.0), top: Val::Px(-5.0), bottom: Val::Px(-5.0) }, ..default() }));
                }
            });
            e.insert(PlanetCard(kind, tier));
            if next {
                e.insert(First { shown: true });
            }
        }
    });
    // where that goes. (The worlds after it are what a tier is.)
    let tier = if selected.planet == kind { selected.tier } else { (1..=deepest).rev().find(|t| save.is_open(kind, *t)).unwrap_or(1) };
    p.spawn(Node { justify_content: JustifyContent::Center, height: Val::Px(22.0), ..row(7.0) }).with_children(|p| {
        let chain = PlanetKind::chain_from(kind, tier);
        if chain.len() == 1 {
            p.spawn(kit.scrawl(if deepest > 1 { format!("tier {tier}: here, and nowhere else") } else { "one world, there and back".into() }, 17.0));
            return;
        }
        p.spawn(kit.scrawl(format!("tier {tier}: here"), 17.0));
        for w in &chain[1..] {
            p.spawn(kit.scrawl("→", 17.0));
            if *w != PlanetKind::DarkMoon || seen(save, *w) {
                p.spawn(kit.scrawl(w.def().name, 17.0));
            } else {
                // (that one has no name before he has been through it)
                p.spawn((Node { width: Val::Px(84.0), height: Val::Px(17.0), ..default() }, kit.strip(Tape::Violet), UiTransform::from_rotation(Rot2::radians(-0.02))));
            }
        }
    });
}

/// Nobody goes there on purpose.
fn uncharted(p: &mut Nest, kit: &Kit, s: &Stop, met: bool) {
    let d = s.kind.def();
    p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(s.at.x - 150.0), width: Val::Px(300.0), top: Val::Px(s.at.y + s.wide * 0.5 + 14.0), align_items: AlignItems::Center, ..column(4.0) }, Motion::from(Vec2::new(0.0, 200.0), 0.22))).with_children(|p| {
        kit.tape(p, Tape::Violet, if met { d.name } else { "NOT ON ANY CHART" }, 17.0, 0.02);
        p.spawn((chalk(kit, if met { "tier 3 goes through it. hold your breath." } else { "something is there. tier 3 goes through it." }, 18.0), TextLayout::new_with_justify(Justify::Center)));
    });
}
