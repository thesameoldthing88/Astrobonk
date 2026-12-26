//! WHERE TO: the worlds themselves (`crate::worlds`), turning, on the way home as he drew it.
//!
//! The line is dashes, laid one after another when the page opens, gold as far as he has got.
//! It goes on through whatever he has not seen yet, which is a shape in front of the stars, and
//! ends in a small green dot. He can set out from any world up to the first one he has not beaten
//! (`MetaSave::is_open`); there is a ring of chalk round the one that ENTER goes to, and one sheet of
//! paper for all of them says what that one is ([`redeal`]).
//!
//! What a click does, and a key, is `menus::planet_select_input`. The road itself is
//! `content::journey`: a world more on it is a [`Spot`] more here.

use super::finger::First;
use super::front::{chalk, heading, hosting_slip, page};
use super::kit::{column, hex, row, Kit, Motion, Nest, Tape, CREAM, FADED, GOLD, INK, SHEET_PAD};
use super::menus::{BackBtn, CoopNote, MenuRoot, PlanetCard, Selected};
use super::patches::{Patch, Sign};
use super::scraps::Scraps;
use super::FitToScreen;
use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::input::Act;
use crate::net::NetRole;
use crate::save::MetaSave;
use crate::worlds::{met, Globes, ROOM};
use crate::worn::Parts;
use bevy::prelude::*;

/// The page is laid out on this.
const PAGE: Vec2 = Vec2::new(1240.0, 690.0);
const GREEN: Color = hex(0x7DF08E);

/// A stop on the page: where its middle is, and how many units it is across.
#[derive(Clone, Copy)]
struct Spot {
    at: Vec2,
    wide: f32,
}

const fn spot(x: f32, y: f32, wide: f32) -> Spot {
    Spot { at: Vec2::new(x, y), wide }
}

/// In the order of the road (`journey::STOPS`), and about as big as they are next to one another.
const SPOTS: [Spot; journey::HOME + 1] = [
    spot(168.0, 270.0, 226.0),
    spot(436.0, 214.0, 212.0),
    spot(640.0, 338.0, 92.0),
    spot(832.0, 232.0, 184.0),
    spot(1040.0, 352.0, 158.0),
    spot(1172.0, 104.0, 78.0),
];
const HOME: Vec2 = SPOTS[journey::HOME].at;

/// Points on his line, [`LEG`] of them from one stop to the next. (It does not go straight. He was
/// on a rock at the time.)
pub(super) fn way() -> Vec<Vec2> {
    let at = |i: usize| SPOTS[i].at;
    let via = [
        Vec2::new(-70.0, 470.0),
        Vec2::new(16.0, 410.0),
        at(0),
        Vec2::new(300.0, 170.0),
        at(1),
        Vec2::new(556.0, 322.0),
        at(2),
        Vec2::new(716.0, 300.0),
        at(3),
        Vec2::new(944.0, 268.0),
        at(4),
        Vec2::new(1140.0, 268.0),
        HOME,
    ];
    let mut out = Vec::new();
    for i in 0..via.len() - 1 {
        let p = |k: isize| via[(i as isize + k).clamp(0, via.len() as isize - 1) as usize];
        let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
        for j in 0..LEG / 2 {
            let t = j as f32 / (LEG / 2) as f32;
            out.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    out.push(HOME);
    out
}

/// One dash of it: its middle, how it lies, and which leg of the road it is on (0 leads to the
/// first world).
struct Dash {
    at: Vec2,
    turn: f32,
    leg: usize,
}

const LONG: f32 = 11.0;
pub(super) const LEG: usize = 80;

fn dashes() -> Vec<Dash> {
    /// From the start of one to the start of the next.
    const STEP: f32 = 19.0;
    let pts = way();
    let (mut run, mut next) = (0.0, 0.0);
    let mut out = Vec::new();
    for (i, w) in pts.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let long = a.distance(b);
        while next <= run + long && long > 0.0 {
            let c = a.lerp(b, (next - run) / long);
            next += STEP;
            // (behind a world, or where the last word of it is written)
            let hidden = SPOTS.iter().any(|s| c.distance(s.at) < s.wide * 0.5 + 9.0) || (c.x > HOME.x - 44.0 && c.y > HOME.y && c.y < HOME.y + 72.0);
            if !hidden {
                out.push(Dash { at: c, turn: (b - a).to_angle(), leg: i / LEG });
            }
        }
        run += long;
    }
    out
}

pub fn spawn_planet_select(mut commands: Commands, save: Res<MetaSave>, selected: Res<Selected>, role: Res<NetRole>, note: Res<CoopNote>, kit: Res<Kit>, scraps: Res<Scraps>, globes: Res<Globes>) {
    commands.spawn((MenuRoot, Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, padding: UiRect::all(Val::Px(8.0)), ..page() })).with_children(|p| {
        // (what is fitted is one thing, the page: everything on it is where he put it)
        p.spawn((FitToScreen::Menu, Visibility::Hidden, Node { flex_shrink: 0.0, ..default() })).with_children(|p| {
            p.spawn(Node { width: Val::Px(PAGE.x), height: Val::Px(PAGE.y), flex_shrink: 0.0, ..default() }).with_children(|p| {
                line(p, &save);
                home(p, &kit, &scraps, met(&save, journey::HOME));
                let ring = SPOTS[journey::place(selected.planet).min(journey::HOME)];
                p.spawn((Chalk, over(ring.at, Vec2::splat(ring.wide * 1.26)), kit.picture(&scraps.ring, CREAM.with_alpha(0.95)), Motion::pop(0.75).leaning(0.12)));
                for i in 0..SPOTS.len() {
                    world(p, &kit, &globes, i, met(&save, i));
                }
                p.spawn((Names, over(PAGE * 0.5, PAGE))).with_children(|p| names(p, &kit, &save, &selected));
                paper(p, &kit, &scraps, &save, &selected);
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

/// Something of that size with its middle there.
fn over(at: Vec2, size: Vec2) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(at.x - size.x * 0.5), top: Val::Px(at.y - size.y * 0.5), width: Val::Px(size.x), height: Val::Px(size.y), ..default() }
}

fn line(p: &mut Nest, save: &MetaSave) {
    // gold as far as he has got: up to the first world that is not behind him
    let reached = journey::fights().take_while(|(w, _)| save.counters.behind(*w)).count();
    for (n, d) in dashes().iter().enumerate() {
        p.spawn((
            Node { border_radius: BorderRadius::all(Val::Px(2.5)), ..over(d.at, Vec2::new(LONG, 5.0)) },
            BackgroundColor(if d.leg <= reached { GOLD } else { CREAM.with_alpha(0.72) }),
            Outline { width: Val::Px(1.6), offset: Val::Px(0.0), color: INK.with_alpha(0.75) },
            Motion::pop(0.05 + 0.007 * n as f32).leaning(d.turn),
        ));
    }
}

fn home(p: &mut Nest, kit: &Kit, scraps: &Scraps, met: bool) {
    p.spawn((over(HOME, Vec2::splat(if met { 190.0 } else { 92.0 })), kit.picture(&kit.glow, GREEN.with_alpha(0.55)), Motion::pop(0.5).throbbing(0.16, 0.32)));
    if !met {
        p.spawn((Node { border_radius: BorderRadius::MAX, ..over(HOME, Vec2::splat(14.0)) }, BackgroundColor(GREEN), Outline { width: Val::Px(2.0), offset: Val::Px(0.0), color: INK }, Motion::pop(0.5)));
        p.spawn((over(HOME, Vec2::new(86.0, 46.0)), kit.picture(&scraps.ring, CREAM.with_alpha(0.9)), Motion::pop(0.62).leaning(-0.10)));
    }
    p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(HOME.x - 30.0), top: Val::Px(HOME.y + if met { 44.0 } else { 20.0 }), ..default() }, Motion::pop(0.70).leaning(-0.05))).with_children(|p| {
        p.spawn(chalk(kit, "home", 30.0));
    });
}

/// The picture of one of them on the page.
#[derive(Component)]
pub struct WorldPicture(usize);

fn world(p: &mut Nest, kit: &Kit, globes: &Globes, i: usize, met: bool) {
    let (s, kind) = (SPOTS[i], journey::stop(i).world);
    if i == journey::HOME && !met {
        return;
    }
    let halo = super::leg::halo(kind);
    let late = 0.10 + 0.07 * i as f32;
    p.spawn((over(s.at, Vec2::splat(s.wide * 1.95)), kit.picture(&kit.glow, halo.with_alpha(if met { 0.42 } else { 0.16 })), Motion::pop(late)));
    if met {
        let mut e = p.spawn((WorldPicture(i), over(s.at, Vec2::splat(s.wide * ROOM)), kit.picture(&globes.pictures[i], Color::WHITE), Motion::pop(late), Interaction::default()));
        // (the world itself goes there as well as its name does)
        if i != journey::HOME {
            e.insert(PlanetCard(kind));
        }
        return;
    }
    // (what he has not met yet is a shape in front of the stars)
    p.spawn((
        Node { border_radius: BorderRadius::MAX, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..over(s.at, Vec2::splat(s.wide)) },
        BackgroundColor(Color::srgb(0.045, 0.045, 0.12)),
        Outline { width: Val::Px(2.0), offset: Val::Px(0.0), color: halo.with_alpha(0.30) },
        Motion::pop(late),
    ))
    .with_children(|p| {
        p.spawn((Text::new("?"), kit.font(&kit.display, (s.wide * 0.36).max(30.0)), TextColor(CREAM.with_alpha(0.5))));
    });
}

/// Whichever is pointed at goes round a little faster, or has its name pointed at.
pub(super) fn eager(q: Query<(&Interaction, &WorldPicture)>, names: Query<(&Interaction, &PlanetCard)>, mut globes: ResMut<Globes>) {
    for (i, w) in &q {
        let on = *i != Interaction::None || names.iter().any(|(i, c)| *i != Interaction::None && c.0 == journey::stop(w.0).world);
        if globes.eager[w.0] != on {
            globes.eager[w.0] = on;
        }
    }
}

/// The chalk round the world he sets out from.
#[derive(Component)]
pub struct Chalk;
/// What they are called: laid out again when another one is meant.
#[derive(Component)]
pub struct Names;
/// What is written on the sheet: the same.
#[derive(Component)]
pub struct Ticket;

/// The chalk has gone round another one.
#[allow(clippy::type_complexity)]
pub(super) fn redeal(
    mut commands: Commands,
    (selected, save, kit): (Res<Selected>, Res<MetaSave>, Res<Kit>),
    mut ring: Query<(&mut Node, &mut Motion), With<Chalk>>,
    sheets: Query<(Entity, Has<Names>), Or<(With<Names>, With<Ticket>)>>,
    mut was: Local<Option<PlanetKind>>,
) {
    let now = selected.planet;
    if was.replace(now).is_none_or(|w| w == now) {
        return;
    }
    let s = SPOTS[journey::place(now).min(journey::HOME)];
    for (mut node, mut motion) in &mut ring {
        *node = over(s.at, Vec2::splat(s.wide * 1.26));
        motion.replay();
    }
    for (e, name) in &sheets {
        commands.entity(e).despawn_related::<Children>().with_children(|p| if name { names(p, &kit, &save, &selected) } else { ticket(p, &kit, &save, now) });
    }
}

fn names(p: &mut Nest, kit: &Kit, save: &MetaSave, selected: &Selected) {
    for (i, (kind, _)) in journey::fights().enumerate() {
        let s = SPOTS[i];
        if !met(save, i) {
            continue;
        }
        const WIDE: f32 = 260.0;
        let place = Node { position_type: PositionType::Absolute, left: Val::Px(s.at.x - WIDE * 0.5), top: Val::Px(s.at.y + s.wide * 0.5 + 6.0), width: Val::Px(WIDE), justify_content: JustifyContent::Center, ..default() };
        p.spawn(place).with_children(|p| {
            let next = kind == selected.planet;
            let mut e = kit.button_with(p, if next { Tape::Gold } else { Tape::Mint }, None, kind.def().name, 16.0, |p| {
                if save.counters.behind(kind) {
                    p.spawn((kit.patch_image(Patch::Sign(Sign::Flag)), Node { width: Val::Px(21.0), height: Val::Px(21.0), margin: UiRect { left: Val::Px(-3.0), right: Val::Px(-4.0), top: Val::Px(-5.0), bottom: Val::Px(-5.0) }, ..default() }));
                }
            });
            e.insert(PlanetCard(kind));
            // (everybody can see already that it is the one: the finger starts there, and goes along
            // the road from it)
            if next {
                e.insert(First { shown: true });
            }
        });
    }
}

/// The one sheet of paper: whatever there is to know about the world with the chalk round it.
fn paper(p: &mut Nest, kit: &Kit, scraps: &Scraps, save: &MetaSave, selected: &Selected) {
    const WIDE: f32 = 620.0;
    p.spawn((
        super::Taken,
        kit.paper(Node { position_type: PositionType::Absolute, left: Val::Px(PAGE.x * 0.5 - WIDE * 0.5), bottom: Val::Px(6.0), width: Val::Px(WIDE), padding: UiRect { top: Val::Px(22.0), ..SHEET_PAD }, align_items: AlignItems::Stretch, ..column(0.0) }),
        Motion::from(Vec2::new(0.0, 360.0), 0.12).leaning(-0.008),
    ))
    .with_children(|p| {
        // held down, or it would be off
        p.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(6.0), top: Val::Px(-12.0), width: Val::Px(36.0), height: Val::Px(36.0), ..default() }, kit.picture(&scraps.pin, Color::WHITE)));
        p.spawn((Ticket, Node { align_items: AlignItems::Center, ..column(9.0) })).with_children(|p| ticket(p, kit, save, selected.planet));
    });
}

fn ticket(p: &mut Nest, kit: &Kit, save: &MetaSave, kind: PlanetKind) {
    let Some(fight) = journey::fight(kind) else { return };
    let beaten = save.counters.beaten.get(&kind).copied().unwrap_or(0);
    // what he has from there is stuck on the edge of it: what it does, and what would make it better
    if let Some(s) = Parts::earned(&save.counters).shine(fight.part) {
        let edge = Node { position_type: PositionType::Absolute, left: Val::Px(-64.0), top: Val::Px(8.0), ..default() };
        p.spawn((edge, Motion::slap(-0.11, 0.34))).with_children(|p| {
            p.spawn((kit.patch(Patch::Part(fight.part, s), 86.0), super::wardrobe::label(fight.part, s)));
        });
    }
    p.spawn((kit.print(kind.def().desc, 14.0, FADED), TextLayout::new_with_justify(Justify::Center)));
    let clock = format!("{}:{:02} on the clock", (fight.clock / 60.0) as u32, (fight.clock % 60.0) as u32);
    let who = fight.boss.def().name;
    // (what he has never seen is covered up, as it is everywhere else on the page)
    let waits = match beaten {
        0 => "and somebody waits at the end of it".to_string(),
        1 => format!("and {who}, once more"),
        n => format!("and {who}, beaten {n} times"),
    };
    p.spawn((kit.scrawl(format!("{clock}, {waits}"), 18.0), TextLayout::new_with_justify(Justify::Center)));
    if journey::place(kind) > 0 {
        p.spawn(kit.scrawl("there is a lunch box in the capsule. Dot packed it.", 17.0));
    }
    kit.button(p, Tape::Gold, Some(Act::Big), "SET OUT", 21.0).insert(PlanetCard(kind));
}

/// Every leg of the road is on the page, in the order one walks it, and no world lies on another.
pub fn self_check() -> Result<(), String> {
    let d = dashes();
    let mut last = 0;
    for leg in 0..=journey::HOME {
        let on = d.iter().filter(|d| d.leg == leg).count();
        if on < 2 {
            return Err(format!("the chart has {on} dashes on leg {leg} of the road"));
        }
    }
    for dash in &d {
        if dash.leg < last {
            return Err(format!("the line on the chart goes back from leg {last} to {}", dash.leg));
        }
        last = dash.leg;
    }
    for (i, a) in SPOTS.iter().enumerate() {
        for b in &SPOTS[..i] {
            if a.at.distance(b.at) < (a.wide + b.wide) * 0.5 + 10.0 {
                return Err(format!("two worlds lie on each other on the chart, at {} and {}", a.at, b.at));
            }
        }
    }
    Ok(())
}
