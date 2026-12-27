//! THE NAME ON THE BOX: ASTROBONK, cut out of paper with big scissors by somebody in a hurry,
//! and dropped on the page a letter at a time, from a height.
//!
//! The O of BONK is a turtle's shell. It says nothing about it. If you leave it alone for a
//! while, somebody looks out.
//!
//! Every letter is its own picture ([`Cuttings`], made at boot on a thread), so each can land,
//! squash, wobble and knock its neighbours by itself. The clock is real time, nothing waits for
//! it, and with reduced motion they are simply there.

use super::ink::{pen, wash, Board, Rings};
use super::kit::{Feel, Kit, Nest};
use super::patches::hue::{CREAM, GOLD, INK};
use bevy::prelude::*;

/// Laid out on this many UI units.
pub const SIZE: Vec2 = Vec2::new(452.0, 262.0);
/// Pixels to a unit: a 4K screen draws it three times as large as it is laid out.
const FINE: f32 = 3.0;
/// Round every letter, for its ink and its shadow.
const PAD: f32 = 15.0;

/// One letter: where its middle goes, how tall it is, how it lies, and its outline on a grid a
/// hundred high (holes run the other way round).
struct Cut {
    at: Vec2,
    high: f32,
    turn: f32,
    wide: f32,
    lit: u32,
    low: u32,
    rings: &'static [&'static [(f32, f32)]],
}

const A: &[&[(f32, f32)]] = &[
    &[(0.0, 98.0), (27.0, 2.0), (70.0, 0.0), (99.0, 97.0), (65.0, 100.0), (61.0, 82.0), (37.0, 83.0), (33.0, 100.0)],
    &[(43.0, 58.0), (57.0, 57.0), (49.0, 27.0)],
];
const S: &[&[(f32, f32)]] = &[&[
    (74.0, 6.0), (30.0, -1.0), (5.0, 17.0), (4.0, 45.0), (22.0, 59.0), (47.0, 63.0), (46.0, 73.0), (9.0, 69.0), (2.0, 95.0), (50.0, 101.0), (77.0, 85.0), (80.0, 55.0), (62.0, 42.0), (36.0, 38.0),
    (37.0, 28.0), (69.0, 33.0),
]];
const T: &[&[(f32, f32)]] = &[&[(0.0, 3.0), (84.0, -1.0), (86.0, 29.0), (60.0, 30.0), (62.0, 100.0), (26.0, 98.0), (28.0, 31.0), (2.0, 33.0)]];
const R: &[&[(f32, f32)]] = &[
    &[(1.0, 0.0), (58.0, 2.0), (80.0, 19.0), (78.0, 47.0), (64.0, 60.0), (88.0, 97.0), (51.0, 101.0), (38.0, 71.0), (36.0, 71.0), (36.0, 100.0), (2.0, 98.0)],
    &[(35.0, 28.0), (35.0, 45.0), (49.0, 44.0), (48.0, 29.0)],
];
const O: &[&[(f32, f32)]] = &[
    &[(26.0, 1.0), (66.0, -1.0), (92.0, 25.0), (90.0, 74.0), (64.0, 101.0), (24.0, 99.0), (0.0, 73.0), (3.0, 25.0)],
    &[(37.0, 33.0), (33.0, 50.0), (37.0, 68.0), (57.0, 68.0), (61.0, 50.0), (57.0, 32.0)],
];
const B: &[&[(f32, f32)]] = &[
    &[(1.0, 1.0), (56.0, 0.0), (77.0, 15.0), (75.0, 38.0), (67.0, 47.0), (83.0, 62.0), (81.0, 87.0), (60.0, 101.0), (3.0, 99.0)],
    &[(35.0, 24.0), (35.0, 38.0), (48.0, 38.0), (48.0, 25.0)],
    &[(35.0, 61.0), (35.0, 76.0), (51.0, 75.0), (51.0, 61.0)],
];
const N: &[&[(f32, f32)]] = &[&[(2.0, 100.0), (0.0, 1.0), (33.0, -1.0), (59.0, 47.0), (57.0, 2.0), (90.0, 0.0), (91.0, 98.0), (60.0, 101.0), (33.0, 54.0), (35.0, 99.0)]];
const K: &[&[(f32, f32)]] = &[&[(2.0, 1.0), (36.0, -1.0), (36.0, 36.0), (57.0, 0.0), (93.0, 5.0), (65.0, 47.0), (95.0, 97.0), (57.0, 101.0), (37.0, 67.0), (38.0, 99.0), (3.0, 100.0)]];

/// In the order they land. The shell stands where the seventh would be.
const SHELL: usize = 6;
const CUTS: [Cut; 9] = [
    Cut { at: Vec2::new(-150.0, -84.0), high: 82.0, turn: -0.10, wide: 99.0, lit: CREAM, low: 0xDDBF97, rings: A },
    Cut { at: Vec2::new(-78.0, -91.0), high: 80.0, turn: 0.05, wide: 80.0, lit: CREAM, low: 0xDDBF97, rings: S },
    Cut { at: Vec2::new(-9.0, -96.0), high: 82.0, turn: -0.03, wide: 86.0, lit: CREAM, low: 0xDDBF97, rings: T },
    Cut { at: Vec2::new(61.0, -92.0), high: 80.0, turn: 0.07, wide: 88.0, lit: CREAM, low: 0xDDBF97, rings: R },
    Cut { at: Vec2::new(136.0, -83.0), high: 82.0, turn: 0.13, wide: 92.0, lit: CREAM, low: 0xDDBF97, rings: O },
    Cut { at: Vec2::new(-162.0, 40.0), high: 134.0, turn: -0.07, wide: 83.0, lit: GOLD, low: 0xE08F1E, rings: B },
    Cut { at: Vec2::new(-54.0, 46.0), high: 130.0, turn: 0.10, wide: 100.0, lit: 0x6FBF4E, low: 0x3F8A3F, rings: &[] },
    Cut { at: Vec2::new(57.0, 40.0), high: 134.0, turn: 0.04, wide: 91.0, lit: GOLD, low: 0xE08F1E, rings: N },
    Cut { at: Vec2::new(167.0, 42.0), high: 136.0, turn: 0.09, wide: 95.0, lit: GOLD, low: 0xE08F1E, rings: K },
];

/// When each comes down, and when they have all come down. The big ones take their time, and the
/// last keeps everybody waiting.
const DOWN: [f32; 9] = [0.0, 0.10, 0.20, 0.30, 0.40, 0.70, 0.88, 1.06, 1.36];
const FALL: f32 = 0.24;
pub const SETTLED: f32 = 1.36 + FALL + 0.5;
/// The lights go up from the middle of the picture, and his name is in the corner: this long
/// before the first of it falls, or half of it has landed before anybody can see.
const LIGHTS: f32 = 0.72;

fn letter(c: &Cut) -> Board {
    let k = c.high / 100.0;
    let (w, h) = (c.wide * k + PAD * 2.0, c.high + PAD * 2.0);
    let mut b = Board::new((w * FINE) as usize, (h * FINE) as usize, w);
    let rings: Rings = c.rings.iter().map(|r| r.iter().map(|&(x, y)| (Vec2::new(x, y) - Vec2::new(c.wide, 100.0) * 0.5) * k).collect()).collect();
    // it lies on the page, and throws a hard little shadow
    let off = |d: Vec2| -> Rings { rings.iter().map(|r| r.iter().map(|p| *p + d).collect()).collect() };
    let edge = c.high * 0.034 + 1.6;
    b.at(Vec2::new(3.4, 5.6), Vec2::ONE, 0.0, |b| b.inked(edge, INK, |b| b.fill(&rings, INK)));
    b.inked(edge, INK, |b| {
        b.fill(&rings, c.low);
        // the thickness of the card, and the light along its upper edges
        b.within(&rings, |b| {
            b.fill(&off(Vec2::new(-c.high * 0.030, -c.high * 0.046)), c.lit);
            b.within(&off(Vec2::new(-c.high * 0.030, -c.high * 0.046)), |b| {
                b.fill(&rings, wash(0xFFFFFF, 0.62));
                b.fill(&off(Vec2::new(c.high * 0.016, c.high * 0.022)), c.lit);
            });
        });
    });
    b
}

/// A turn of `deg` degrees at `r`, from straight up.
fn round(deg: f32, r: f32) -> Vec2 {
    Vec2::from_angle((deg - 90.0).to_radians()) * r
}

/// From above. One plate in the middle, six round it, and the frill.
fn shell(c: &Cut) -> Board {
    let (w, h) = (c.wide * c.high / 100.0 + PAD * 2.0, c.high + PAD * 2.0);
    let mut b = Board::new((w * FINE) as usize, (h * FINE) as usize, w);
    let r = c.high * 0.5;
    let oval = |k: f32| -> Rings {
        vec![(0..72).map(|i| round(i as f32 * 5.0, 1.0)).map(|v| {
            // broad in the shoulders, like the letter
            let e = 2.0 / 2.35;
            Vec2::new(v.x.signum() * v.x.abs().powf(e) * 0.96, v.y.signum() * v.y.abs().powf(e)) * r * k
        }).collect()]
    };
    b.at(Vec2::new(3.4, 5.6), Vec2::ONE, 0.0, |b| b.inked(6.2, INK, |b| b.fill(&oval(1.0), INK)));
    let on = |deg: f32, k: f32| {
        let v = round(deg, 1.0);
        let e = 2.0 / 2.35;
        Vec2::new(v.x.signum() * v.x.abs().powf(e) * 0.96, v.y.signum() * v.y.abs().powf(e)) * r * k
    };
    b.inked(6.2, INK, |b| {
        let rim = oval(1.0);
        b.fill(&rim, 0xD9B98C);
        b.within(&rim, |b| b.at(Vec2::new(-2.2, -3.4), Vec2::ONE, 0.0, |b| b.fill(&oval(1.0), 0xFFF0CF)));
        for i in 0..18 {
            let a = i as f32 * 20.0 + 10.0;
            b.fill(&super::ink::fatten(&[on(a, 0.86), on(a, 1.02)], 1.3), 0x6B5138);
        }
        b.fill(&oval(0.86), 0x1F3A2B);
        // the six
        let tints = [0x7CC653, 0x5FAF48, 0x86CE5C, 0x68B94D, 0x77C452, 0x57A745];
        let mut plate = |pts: Vec<Vec2>, lit: u32, low: u32| {
            let ring: Rings = vec![pts];
            b.fill(&ring, 0xFFF0CF);
            let mid = ring[0].iter().copied().sum::<Vec2>() / ring[0].len() as f32;
            let inner: Rings = vec![ring[0].iter().map(|p| mid + (*p - mid) * (1.0 - 4.6 / (*p - mid).length().max(1.0))).collect()];
            b.fill(&inner, low);
            b.within(&inner, |b| {
                let up: Rings = vec![inner[0].iter().map(|p| *p + Vec2::new(-2.0, -3.6)).collect()];
                b.fill(&up, lit);
            });
        };
        for (i, lit) in tints.into_iter().enumerate() {
            let a = i as f32 * 60.0 + 30.0;
            let gap = 2.6;
            let mut pts: Vec<Vec2> = (0..=6).map(|j| on(a - 30.0 + gap + (60.0 - 2.0 * gap) * j as f32 / 6.0, 0.80)).collect();
            pts.extend([on(a + 30.0 - gap * 1.8, 0.47), on(a, 0.43), on(a - 30.0 + gap * 1.8, 0.47)]);
            plate(pts, lit, super::ink::blend(lit, 0x1F5A2E, 0.5));
        }
        // the one in the middle: darker, and there is the hole in the O
        plate((0..6).map(|i| on(i as f32 * 60.0, 0.385)).collect(), 0x2F6E3C, 0x23542F);
        // light on the dome
        b.draw("M-37 -30 C-31 -42 -18 -49 -4 -50", 4.2, wash(0xFFFFFF, 0.55));
        b.draw("P-41 -20 1", 4.2, wash(0xFFFFFF, 0.55));
    });
    b
}

/// Who lives in it, looking up out of the top.
fn head() -> Board {
    let mut b = Board::new((64.0 * FINE) as usize, (74.0 * FINE) as usize, 64.0);
    b.inked(4.6, INK, |b| {
        let skull = vec![pen("M-15 34 C-15 20 -23 12 -23 -4 C-23 -20 -13 -28 0 -28 C13 -28 23 -20 23 -4 C23 12 15 20 15 34 Z", 2.0).remove(0).pts];
        b.solid_by(&skull, 0xBFDD72, 0x8FB556, Vec2::new(-3.0, -2.6));
        for s in [-1.0f32, 1.0] {
            b.fill(&super::ink::oval(Vec2::new(11.0 * s, -8.0), Vec2::new(5.6, 6.8)), 0x14131F);
            b.fill(&super::ink::disc(Vec2::new(11.0 * s + 1.8, -10.6), 2.1), 0xFFFFFF);
            // a lid on each, half down, lower at the outside
            let lid = vec![vec![Vec2::new(11.0 * s - 8.0, -18.0), Vec2::new(11.0 * s + 8.0, -18.0), Vec2::new(11.0 * s + 8.0, -11.0 + 1.6 * s), Vec2::new(11.0 * s - 8.0, -11.0 - 1.6 * s)]];
            b.fill(&lid, 0xAACB62);
            b.draw(&format!("M{} {} L{} {}", 11.0 * s - 6.4, -11.0 - 1.3 * s, 11.0 * s + 6.4, -11.0 + 1.3 * s), 2.0, INK);
        }
        b.draw("M-8 7 C-4 4.6 4 4.6 8 7", 2.2, INK);
        b.draw("P-2.4 -1 1 P2.4 -1 1", 1.5, INK);
    });
    b
}

/// The letters, cut.
#[derive(Resource, Clone)]
pub struct Cuttings {
    letters: Vec<(Handle<Image>, Vec2)>,
    head: Handle<Image>,
}

impl FromWorld for Cuttings {
    fn from_world(world: &mut World) -> Self {
        let boards: Vec<Board> = std::thread::scope(|s| {
            let jobs: Vec<_> = CUTS.iter().enumerate().map(|(i, c)| s.spawn(move || if i == SHELL { shell(c) } else { letter(c) })).chain(std::iter::once(s.spawn(head))).collect();
            jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Board::new(4, 4, 4.0))).collect()
        });
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut hang = |b: &Board| (images.add(picture(b)), Vec2::new(b.w as f32, b.h as f32) / FINE);
        let mut all: Vec<_> = boards.iter().map(&mut hang).collect();
        let head = all.pop().map(|(h, _)| h).unwrap_or_default();
        Self { letters: all, head }
    }
}

/// A board as a texture for the interface.
pub fn picture(b: &Board) -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let mut image = Image::new(
        Extent3d { width: b.w as u32, height: b.h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        b.bytes(INK),
        TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

/// The whole name; its clock.
#[derive(Component)]
pub struct Logo {
    pub at: f32,
    /// Who has already been heard to land.
    landed: usize,
    /// How far out he is, how long until he looks, and whether he has been seen.
    out: f32,
    peek: f32,
}

#[derive(Component)]
pub struct Letter(usize);
#[derive(Component)]
pub struct Lodger;

/// Set it on a page. `fresh` drops it there; otherwise it has been there all along.
pub fn logo<'a>(p: &'a mut Nest, kit: &Kit, cut: &Cuttings, fresh: bool) -> EntityCommands<'a> {
    let mut e = p.spawn((
        Logo { at: if fresh { -LIGHTS } else { 60.0 }, landed: if fresh { 0 } else { CUTS.len() }, out: 0.0, peek: 14.0 },
        Node { width: Val::Px(SIZE.x), height: Val::Px(SIZE.y), flex_shrink: 0.0, ..default() },
    ));
    let place = |mid: Vec2, size: Vec2| {
        let c = SIZE * 0.5 + mid - size * 0.5;
        Node { position_type: PositionType::Absolute, left: Val::Px(c.x), top: Val::Px(c.y), width: Val::Px(size.x), height: Val::Px(size.y), ..default() }
    };
    let hidden = if fresh { Visibility::Hidden } else { Visibility::Inherited };
    e.with_children(|p| {
        // (he is behind the shell and in front of everything else)
        for (i, c) in CUTS.iter().enumerate() {
            if i == SHELL {
                p.spawn((Lodger, place(c.at + Vec2::new(6.0, -50.0), Vec2::new(64.0, 74.0)), kit.picture(&cut.head, Color::WHITE), UiTransform::default(), Visibility::Hidden, ZIndex(1)));
            }
            let Some((image, size)) = cut.letters.get(i) else { continue };
            p.spawn((
                Letter(i),
                place(c.at, *size),
                kit.picture(image, Color::WHITE),
                UiTransform { rotation: Rot2::radians(c.turn), ..default() },
                hidden,
                ZIndex(if i == SHELL { 2 } else { 0 }),
            ));
        }
    });
    e
}

/// A letter has met the page.
#[derive(Message, Clone, Copy)]
pub struct Thud {
    /// One of the big ones.
    pub heavy: bool,
    pub last: bool,
}

pub(super) fn drop_letters(
    time: Res<Time<Real>>,
    feel: Res<Feel>,
    curtain: Option<Res<crate::curtain::Curtain>>,
    mut logos: Query<(&mut Logo, &Children)>,
    mut letters: Query<(&Letter, &mut UiTransform, &mut Visibility), Without<Lodger>>,
    mut lodger: Query<(&mut UiTransform, &mut Visibility), With<Lodger>>,
    mut thud: MessageWriter<Thud>,
) {
    let dt = time.delta_secs().min(feel.step.max(0.034));
    for (mut l, kids) in &mut logos {
        // nobody would see it in the dark
        if curtain.as_ref().is_some_and(|c| c.is_dark()) && l.at < SETTLED {
            continue;
        }
        let before = l.at;
        l.at += dt;
        let still = feel.shake <= 0.01;
        if still && l.at < SETTLED {
            l.at = 60.0;
            l.landed = CUTS.len();
        }
        let t = l.at;
        while l.landed < CUTS.len() && t >= DOWN[l.landed] + FALL {
            l.landed += 1;
            let last = l.landed == CUTS.len();
            thud.write(Thud { heavy: l.landed > 5, last });
            if last {
                // (what takes a picture of the title waits for this line: tools/dev/windows.sh)
                crate::playlog::line(format!("title up: after {:.1} s", time.elapsed_secs()));
            }
        }
        // ---- the lodger: when it has been quiet for long enough
        l.peek -= dt;
        if l.peek < -5.5 {
            l.peek = 26.0;
        }
        let want = f32::from(l.peek < 0.0 && t > SETTLED);
        let slow = if want > l.out { 1.6 } else { 7.0 };
        l.out += (want - l.out) * (1.0 - (-slow * dt).exp());
        let out = l.out;
        let settled = before > SETTLED && t > SETTLED;
        for e in kids.iter() {
            if let Ok((mut tf, mut vis)) = lodger.get_mut(e) {
                let show = if out > 0.02 { Visibility::Inherited } else { Visibility::Hidden };
                vis.set_if_neq(show);
                if out > 0.02 {
                    tf.translation = Val2::px(0.0, 34.0 * (1.0 - out));
                    tf.rotation = Rot2::radians(0.10 + 0.10 * (t * 0.9).sin() * out);
                }
                continue;
            }
            let Ok((letter, mut tf, mut vis)) = letters.get_mut(e) else { continue };
            let i = letter.0;
            let c = &CUTS[i];
            if settled {
                // the ones above him make room
                let near = matches!(i, 2 | 3);
                let want = Val2::px(0.0, if near { -5.0 * out } else { 0.0 });
                if near && tf.translation != want {
                    tf.translation = want;
                }
                continue;
            }
            let t = t - DOWN[i];
            if t < 0.0 {
                continue;
            }
            vis.set_if_neq(Visibility::Inherited);
            let (mut y, sx, sy);
            let mut turn = c.turn;
            if t < FALL {
                let k = t / FALL;
                y = -(1.0 - k * k) * 460.0;
                (sx, sy) = (0.90, 1.14);
                turn += 0.30 * (1.0 - k) * if i % 2 == 0 { 1.0 } else { -1.0 };
            } else {
                let q = t - FALL;
                let give = (-9.0 * q).exp() * (25.0 * q).cos();
                (sx, sy) = (1.0 + 0.24 * give, 1.0 - 0.30 * give);
                y = c.high * 0.13 * give.max(0.0);
                turn += 0.075 * (-6.5 * q).exp() * (23.0 * q).sin() * if i % 2 == 0 { 1.0 } else { -1.0 };
                // and it feels the ones that come after it
                for (j, d) in DOWN.iter().enumerate().skip(i + 1) {
                    let q = l.at - d - FALL;
                    if (0.0..0.6).contains(&q) {
                        let near = (1.0 - CUTS[j].at.distance(c.at) / 420.0).max(0.0);
                        let heavy = if j == CUTS.len() - 1 { 16.0 } else if j >= 5 { 9.0 } else { 5.0 };
                        y -= heavy * near * (-7.0 * q).exp() * (17.0 * q).sin().abs();
                    }
                }
            }
            *tf = UiTransform { translation: Val2::px(0.0, y), scale: Vec2::new(sx, sy), rotation: Rot2::radians(turn) };
        }
    }
}

/// Heard, too.
pub(super) fn thuds(mut thud: MessageReader<Thud>, desk: Option<Res<crate::audio::Desk>>, mut n: Local<f32>) {
    use crate::messages::Sfx;
    use crate::mixer::{Cmd, Cue};
    for t in thud.read() {
        let Some(desk) = &desk else { continue };
        *n = if t.last { 0.0 } else { *n + 1.0 };
        desk.say(Cmd::Play(if t.last { Cue::new(Sfx::Bonk) } else { Cue { db: -7.0, pitch: *n * 0.7 - 3.0, ..Cue::new(Sfx::Land) } }));
    }
}
