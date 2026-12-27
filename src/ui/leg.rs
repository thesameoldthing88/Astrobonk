//! THE PIECE OF THE ROAD HE HAS JUST WALKED, while the next world is put up behind the dark
//! (`passage::Part::Chart`): the world he leaves, with his flag in it; the dashes, laid one after
//! another the way they lie on the chart; his own head, hopping along them; and the next one, which
//! is stamped with its name as he gets there. It is a drawing, his, because nobody has a photograph of
//! a world he has not been to yet.
//!
//! It is up for a second and a half, and longer if whatever is behind the dark wants longer. If that
//! is very long it goes, and somebody walks through the dark instead (`dark`).

use super::ink::{disc, fatten, oval, slab, wash, Board};
use super::kit::{column, hex, Kit, Motion, Nest, Tape, GOLD, INK as INKED};
use super::logo::picture;
use super::patches::hue::*;
use super::patches::{Patch, Sign};
use super::route::{way, LEG};
use super::visor::Visor;
use crate::content::characters::SuitKind;
use crate::content::journey;
use crate::content::planets::PlanetKind;
use crate::messages::{Sfx, SfxMsg};
use crate::milo::Face;
use crate::passage::{self, Part, CHART};
use crate::player::LocalPlayer;
use crate::run::{PlayerState, RunState};
use bevy::prelude::*;

/// From the middle of one world to the middle of the next, interface units, and from one dash to
/// the next.
const FAR: f32 = 540.0;
const STEP: f32 = 25.0;
/// Seconds of the show: the first dash, the last, and the name of where he has got to.
const FROM: f32 = 0.12;
const TILL: f32 = 0.92;
const NAMED: f32 = 1.00;
/// It is out of the way this quickly, before the hole has opened as far as him.
const GONE: f32 = 0.13;
/// Units across a drawing of a world, and the world in it.
const BOARD: f32 = 150.0;
const ROUND: f32 = 52.0;

/// Every world as he would draw it.
#[derive(Resource)]
pub struct Marbles([Handle<Image>; PlanetKind::ALL.len()]);

impl FromWorld for Marbles {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self(PlanetKind::ALL.map(|k| images.add(picture(&marble(k)))))
    }
}

fn marble(kind: PlanetKind) -> Board {
    let v = Vec2::new;
    let mut b = Board::new(330, 330, BOARD);
    let ball = disc(Vec2::ZERO, ROUND);
    let (lit, shade) = match kind {
        PlanetKind::Moon | PlanetKind::Camp => (0xC5C9EE, 0x8D90C4),
        PlanetKind::Mars => (0xF08A4B, 0xBE5533),
        PlanetKind::Pebble => (0xFFB9D6, 0xE0789F),
        PlanetKind::Brrrr9 => (0xDDF6FF, 0x92C4EA),
        PlanetKind::DarkMoon => (0x5A49A6, 0x33286E),
        PlanetKind::Home => (0x93DB72, 0x57A65A),
    };
    b.inked(3.4, INK, |b| {
        // whatever stands on it, behind its edge
        match kind {
            PlanetKind::Pebble => {
                for a in [-0.9f32, -0.55, 0.45, 0.8, 1.2] {
                    let (d, t) = (v(a.sin(), -a.cos()), v(a.cos(), a.sin()));
                    b.fill(&fatten(&[d * 48.0, d * 60.0 + t * 3.0], 2.6), 0xE0789F);
                    b.fill(&fatten(&[d * 48.0, d * 57.0 - t * 5.0], 2.4), 0xFF9CC4);
                }
            }
            PlanetKind::Home => {
                b.fill(&slab(v(0.0, -56.0), v(11.0, 10.0), 1.5), CREAM_LOW);
                b.draw("M-16 -62 L0 -76 L16 -62 Z", 3.0, 0xD9493A);
                b.fill(&[vec![v(-15.0, -62.0), v(0.0, -76.0), v(15.0, -62.0)]], 0xD9493A);
                b.fill(&slab(v(8.0, -73.0), v(2.6, 5.0), 0.5), 0xA0633F);
                b.fill(&slab(v(-3.0, -52.0), v(3.4, 6.0), 1.0), 0x2C9A5E);
            }
            PlanetKind::Camp => {
                b.at(v(10.0, -58.0), Vec2::ONE, 0.5, |b| b.solid_by(&oval(Vec2::ZERO, v(9.0, 19.0)), 0xF3ECE0, 0xC4B8C8, v(-3.0, -1.0)));
            }
            _ => {}
        }
        b.solid_by(&ball, lit, shade, v(-11.0, -12.0));
    });
    b.within(&ball, |b| match kind {
        PlanetKind::Moon | PlanetKind::Camp => {
            for (x, y, r) in [(-20.0, -14.0, 11.0), (14.0, 8.0, 15.0), (-16.0, 24.0, 7.5), (22.0, -26.0, 6.5), (-38.0, 6.0, 5.0), (2.0, -36.0, 4.5)] {
                b.fill(&oval(v(x, y), v(r, r * 0.86)), shade);
                b.fill(&oval(v(x + r * 0.12, y + r * 0.16), v(r * 0.80, r * 0.66)), 0xAEB2DD);
            }
        }
        PlanetKind::Mars => {
            b.draw("M-60 -14 C-30 -24 0 -4 26 -14 C40 -20 50 -16 62 -10", 8.0, wash(0xBE5533, 0.75));
            b.draw("M-60 16 C-34 8 -8 26 20 16 C38 10 48 14 62 20", 5.0, wash(0xBE5533, 0.75));
            b.draw("M-30 -40 C-14 -34 4 -44 22 -36", 4.0, wash(0xFFC07A, 0.8));
        }
        PlanetKind::Pebble => {
            // the smallest railway there is
            b.draw("M-60 6 C-30 24 30 24 60 6", 5.0, 0xFFF1C4);
            b.draw("M-60 6 C-30 24 30 24 60 6", 1.6, 0xA0633F);
            for (x, y) in [(-24.0, -18.0), (10.0, -26.0), (26.0, -4.0), (-6.0, -4.0), (-30.0, 34.0), (18.0, 36.0)] {
                b.fill(&oval(v(x, y), v(4.6, 3.4)), 0xFFF1F7);
            }
        }
        PlanetKind::Brrrr9 => {
            b.draw("M-22 -50 C-14 -30 -26 -14 -12 0 C-2 12 -14 26 -4 48", 2.6, 0x92C4EA);
            b.draw("M-14 -2 C6 -8 20 2 44 -8", 2.4, 0x92C4EA);
            b.draw("M-6 24 C10 20 22 30 38 26", 2.2, 0x92C4EA);
            b.fill(&oval(v(4.0, -50.0), v(38.0, 13.0)), 0xFFFFFF);
        }
        PlanetKind::DarkMoon => {
            for (x, y) in [(-26.0, 22.0), (-4.0, 34.0), (30.0, 18.0), (-34.0, -10.0)] {
                b.fill(&disc(v(x, y), 5.4), wash(0xFFC65A, 0.35));
                b.fill(&disc(v(x, y), 2.5), 0xFFE2A0);
            }
            for x in [2.0, 18.0] {
                b.fill(&oval(v(x, -16.0), v(4.4, 6.0)), 0xFFFFFF);
                b.fill(&disc(v(x + 1.2, -15.0), 2.0), INK);
            }
        }
        PlanetKind::Home => {
            b.draw("M-60 10 C-30 0 -10 22 14 10 C34 2 46 12 62 6", 5.0, wash(0x57A65A, 0.8));
            for (x, y, c) in [(-24.0, -14.0, 0xFFF4DC), (18.0, -20.0, 0xFFC83D), (30.0, 26.0, 0xFF8FB8), (-10.0, 30.0, 0xFFF4DC), (-34.0, 26.0, 0xFFC83D)] {
                b.fill(&disc(v(x, y), 3.2), c);
            }
        }
    });
    // the light on it, one stroke
    b.draw("M-40 -12 C-36 -28 -26 -38 -12 -42", 4.0, wash(0xFFFFFF, 0.55));
    b
}

/// How big each of them is drawn, next to the others.
fn big(kind: PlanetKind) -> f32 {
    let r = kind.def().radius;
    BOARD * (0.42 + 0.68 * (r / 64.0).min(1.0))
}

/// The leg that leads to a row of the road, as it lies on the chart, but always as long: points
/// round the middle of the glass, and how long they are together.
fn leg(to: usize) -> (Vec<Vec2>, f32) {
    let way = way();
    let pts = &way[to * LEG..=(to + 1) * LEG];
    let (a, b) = (pts[0], pts[LEG]);
    let k = FAR / a.distance(b).max(1.0);
    let pts: Vec<Vec2> = pts.iter().map(|p| (*p - (a + b) * 0.5) * k).collect();
    let long = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    (pts, long)
}

/// So far along it: where, and which way it goes there.
fn along(pts: &[Vec2], mut far: f32) -> (Vec2, f32) {
    for w in pts.windows(2) {
        let long = w[0].distance(w[1]);
        if far <= long {
            return (w[0].lerp(w[1], far / long.max(1e-3)), (w[1] - w[0]).to_angle());
        }
        far -= long;
    }
    let n = pts.len();
    (pts[n - 1], (pts[n - 1] - pts[n - 2]).to_angle())
}

/// The whole of it.
#[derive(Component)]
pub struct Leg {
    pts: Vec<Vec2>,
    /// Where the dashes begin and end, along the line.
    from: f32,
    to: f32,
    dashes: usize,
    ticked: usize,
    /// Seconds since it was no longer wanted.
    gone: f32,
}

#[derive(Component)]
pub(super) struct Hopper;

/// The second of the show it turns up in. By the show's clock, and not by the page's own, which never
/// goes further in one frame than a thirtieth of a second (`Feel::step`): there is a world being built
/// behind this, and in a frame that takes long his head would hop on where no dash lies yet.
#[derive(Component)]
pub(super) struct Due(f32);

/// Put it up as soon as there is only dark, keep his head hopping, and take it away in time.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn draw(
    mut commands: Commands,
    time: Res<Time<Real>>,
    run: Res<RunState>,
    (kit, marbles): (Res<Kit>, Res<Marbles>),
    me: Query<&PlayerState, With<LocalPlayer>>,
    mut up: Query<(Entity, &mut Leg, &mut UiTransform), Without<Hopper>>,
    mut head: Query<(&mut Motion, &mut Visor), With<Hopper>>,
    mut due: Query<(Entity, &Due, &mut Motion), Without<Hopper>>,
    mut sfx: MessageWriter<SfxMsg>,
) {
    let show = run.between.filter(|b| b.part() == Part::Chart && passage::shows(&run));
    let Some(b) = show else {
        for (e, mut l, mut tf) in &mut up {
            l.gone += time.delta_secs().min(0.05);
            let k = (l.gone / GONE).min(1.0);
            tf.scale = Vec2::splat((1.0 - k * k).max(0.001));
            if k >= 1.0 {
                commands.entity(e).despawn();
            }
        }
        return;
    };
    let t = b.secs();
    if up.is_empty() {
        let suit = me.iter().next().map_or(run.character, |p| p.character);
        put_up(&mut commands, &kit, &marbles, suit, b.door as usize, b.to as usize);
        return;
    }
    for (e, _, mut m) in due.iter_mut().filter(|(_, due, _)| t >= due.0) {
        m.delay = 0.0;
        m.replay();
        commands.entity(e).try_remove::<Due>();
    }
    let k = ((t - FROM) / (TILL - FROM)).clamp(0.0, 1.0);
    for (_, mut l, _) in &mut up {
        let done = (k * l.dashes as f32) as usize;
        if done > l.ticked {
            // (every other one, or it is a zip)
            if done % 2 == 1 && done < l.dashes {
                sfx.write(SfxMsg(Sfx::Tally));
            }
            if done == l.dashes {
                sfx.write(SfxMsg(Sfx::Stamp));
            }
            l.ticked = done;
        }
        for (mut m, mut v) in &mut head {
            // from dash to dash, with both feet
            let far = l.from + (l.to - l.from) * k;
            let (at, _) = along(&l.pts, far);
            let hops = (l.dashes as f32 / 2.0).round().max(1.0);
            let hop = (k * hops * std::f32::consts::PI).sin().abs();
            m.nudge = at + Vec2::new(0.0, -30.0 - 15.0 * hop);
            m.tilt = 0.14 * (k * hops * std::f32::consts::PI).cos() * if k >= 1.0 { 0.0 } else { 1.0 };
            v.gaze = if k >= 1.0 { Vec2::new(0.0, 0.5) } else { Vec2::new(0.9, 0.1) };
            v.face = if k >= 1.0 { Face::Glee } else { Face::Open };
        }
    }
}

fn put_up(commands: &mut Commands, kit: &Kit, marbles: &Marbles, suit: SuitKind, door: usize, to: usize) {
    let to = to.min(journey::HOME);
    let (pts, long) = leg(to);
    let (left, next) = (journey::stop(door).world, journey::stop(to).world);
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let clear = |k: PlanetKind| big(k) * ROUND / BOARD + 16.0;
    let (from, end) = (clear(left), long - clear(next));
    let dashes = ((end - from) / STEP).floor().max(2.0) as usize;
    let over = |at: Vec2, size: Vec2| Node { position_type: PositionType::Absolute, left: Val::Px(at.x - size.x * 0.5), top: Val::Px(at.y - size.y * 0.5), width: Val::Px(size.x), height: Val::Px(size.y), ..default() };
    let world = |p: &mut Nest, k: PlanetKind, at: Vec2, late: f32| {
        p.spawn((over(at, Vec2::splat(big(k) * 1.7)), kit.picture(&kit.glow, halo(k).with_alpha(0.30)), Motion::pop(late)));
        p.spawn((over(at, Vec2::splat(big(k))), kit.picture(&marbles.0[place(k)], Color::WHITE), Motion::pop(late).leaning(0.06)));
    };
    commands
        .spawn((
            Leg { pts: pts.clone(), from, to: end, dashes, ticked: 0, gone: 0.0 },
            crate::film::InThePicture,
            Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..super::front::page() },
            UiTransform::default(),
            GlobalZIndex(9050),
            Pickable::IGNORE,
        ))
        .with_children(|p| {
            // (everything on it is measured from the middle of the glass)
            p.spawn(Node::default()).with_children(|p| {
                world(p, left, a, 0.0);
                if door != journey::CAMP {
                    p.spawn((kit.patch_image(Patch::Sign(Sign::Flag)), over(a + Vec2::new(8.0, -big(left) * 0.42), Vec2::splat(46.0)), Motion::slap(0.10, 0.03)));
                }
                for i in 0..dashes {
                    let part = (i as f32 + 0.5) / dashes as f32;
                    let (at, turn) = along(&pts, from + (end - from) * part);
                    p.spawn((
                        Node { border_radius: BorderRadius::all(Val::Px(3.0)), ..over(at, Vec2::new(14.0, 6.0)) },
                        BackgroundColor(GOLD),
                        Outline { width: Val::Px(1.6), offset: Val::Px(0.0), color: INKED },
                        Due(FROM + (TILL - FROM) * part),
                        Motion::pop(f32::MAX).leaning(turn),
                    ));
                }
                world(p, next, b, 0.0);
                let under = big(next) * ROUND / BOARD + 14.0;
                let name = if next == PlanetKind::Home { "home" } else { next.def().name };
                p.spawn(Node { position_type: PositionType::Absolute, left: Val::Px(b.x - 200.0), top: Val::Px(b.y + under), width: Val::Px(400.0), align_items: AlignItems::Center, ..column(0.0) }).with_children(|p| {
                    p.spawn((Node::default(), Due(NAMED), Motion::slap(-0.04, f32::MAX))).with_children(|p| {
                        kit.tape(p, if next == PlanetKind::Home { Tape::Mint } else { Tape::Gold }, name, 24.0, 0.0);
                    });
                });
                p.spawn((Hopper, Visor::new(suit, 44.0), Node { position_type: PositionType::Absolute, left: Val::Px(-22.0), top: Val::Px(-22.0), ..default() }, Motion::pop(0.02)));
            });
        });
}

/// The light round a world on the chart.
pub(super) fn halo(kind: PlanetKind) -> Color {
    match kind {
        PlanetKind::Mars => hex(0xFFC07A),
        PlanetKind::Pebble => hex(0xFFA9CF),
        PlanetKind::Brrrr9 => hex(0xBDF0FF),
        PlanetKind::DarkMoon => hex(0x9B7BFF),
        PlanetKind::Home => hex(0x7DF08E),
        PlanetKind::Moon | PlanetKind::Camp => hex(0x59E0C8),
    }
}

fn place(k: PlanetKind) -> usize {
    PlanetKind::ALL.iter().position(|w| *w == k).unwrap_or(0)
}

/// Every leg has dashes, and is on the glass from one end to the other (UI is laid out on 720 units
/// of height, or more).
pub fn self_check() -> Result<(), String> {
    if NAMED + 0.3 > CHART {
        return Err("nobody has time to read where he has got to".into());
    }
    for to in 0..=journey::HOME {
        let (pts, long) = leg(to);
        let tall = pts.iter().map(|p| p.y.abs()).fold(0.0, f32::max) + 90.0;
        if !(FAR..FAR * 1.5).contains(&long) || tall > 360.0 {
            return Err(format!("the leg to {:?} is {long:.0} units long and reaches {tall:.0} from the middle", journey::stop(to).world));
        }
    }
    Ok(())
}
