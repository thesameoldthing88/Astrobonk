//! How THE HAND is put together. It has no space of its own: where every piece of it is in the world,
//! `hand::pose` says, on every machine, for the picture and for whatever aims at it; here the pieces are hung
//! there. What one step leaves off and the next begins with is let go of as with all the others (`Blend`).

use super::*;
use crate::bosses::hand::{self, farewell, pose as posing, pose::Pose, pose::SLOTS};
use crate::horde::toys::hand as glove;
use BossKind::TheHand as Kind;

/// The figure on the shelf is so big: whoever holds a world does not fit on one.
const SMALL: f32 = 0.24;
/// ...and with the world in its hand, that one is this big.
const SMALLER: f32 = 0.10;
const WORLD: f32 = 20.0;

fn pack(p: &Pose) -> Stance {
    let p = p.pack();
    std::array::from_fn(|i| p.get(i).copied().unwrap_or_default())
}

fn unpack(s: &Stance) -> Pose {
    Pose::unpack(&std::array::from_fn::<Vec3, SLOTS, _>(|i| s[i]))
}

/// In the game: its pieces are children of somebody who stands somewhere else altogether.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn hang(
    rig: &mut Rig,
    e: &Enemy,
    f: &Fight,
    tf: &Transform,
    tag: &MeshTag,
    planet: &CurrentPlanet,
    now: f32,
    dt: f32,
    tips: impl Iterator<Item = (usize, f32)>,
    kids: &mut Query<(&mut Transform, &mut MeshTag, &mut Visibility), (Without<Enemy>, Without<Player>)>,
) {
    let want = hand::pose(f, e.dir, now, planet.radius, &|d| planet.surface(d));
    let all = unpack(&rig.blend.settle(pack(&want), f.stamp(), LETS_GO, dt)).pieces();
    let (back, size) = (tf.rotation.inverse(), tf.scale.y.max(0.001));
    // Whichever fingertip was hit is the one that goes white. (`act` has seen to it that nobody does so too
    // often. A joiner is only told that it has less left than before: then it is all of those that can be.)
    let mut hit = [0.0f32; 5];
    tips.for_each(|(i, flash)| hit[i.min(4)] = flash);
    let known = hit.iter().any(|h| *h > 0.0);
    const WHITE: u32 = 3 << 14;
    for (i, piece) in rig.pieces.iter().enumerate() {
        let (Some(x), Ok((mut t, mut g, mut seen))) = (all.get(i), kids.get_mut(*piece)) else { continue };
        seen.set_if_neq(if coming(Kind, f) { Visibility::Hidden } else { Visibility::Visible });
        *t = Transform { translation: back * (x.translation - tf.translation) / size, rotation: back * x.rotation, scale: x.scale };
        let tip = ((glove::BONE..glove::KNUCKLE).contains(&i) && (i - glove::BONE) % 3 == 2).then(|| (i - glove::BONE) / 3);
        let struck = tip.is_some_and(|i| if known { hit[i] > 0.0 } else { hand::bare(f, i) });
        // (it does not walk as the horde does, and has no eyes to turn after anybody)
        let own = if struck { tag.0 & WHITE } else { 0 };
        if g.0 != own {
            g.0 = own;
        }
    }
}

fn figure(p: &Pose, small: f32, floor: Vec3) -> Figure {
    let pieces = p.pieces().into_iter().map(|t| Xf::new(Transform { translation: (t.translation - floor) * small, scale: t.scale * small, ..t })).collect();
    Figure { pieces, cloth: None }
}

pub(super) fn whole() -> Figure {
    figure(&posing::upright(Vec3::Y, Vec3::NEG_Z, 0.0, glove::SLEEVE, 0.0, 0.0, 1.0, 0.0), SMALL, Vec3::ZERO)
}

pub(super) fn posed(f: &Fight, now: f32) -> Figure {
    let p = hand::pose(f, Vec3::Y, now, WORLD, &|_| WORLD);
    match f.phase {
        0 => figure(&p, SMALL, Vec3::Y * WORLD),
        _ => figure(&p, SMALLER, Vec3::Y * -WORLD),
    }
}

pub(super) fn moments() -> Vec<Fight> {
    use Step::*;
    let new = |phase: u8, at: u8, step: Step, through: f32| {
        let mut f = Fight { phase, at, step, ..Fight::new(Vec3::Y, Vec3::NEG_Z) };
        let whole = f.whole(Kind);
        (f.t, f.n) = (whole * through, at);
        f.clock = f.began + f.t + if step == Enter { 0.0 } else { hand::PHASES[phase as usize].enter };
        f
    };
    let on = |right: f32, ahead: f32| posing::beside(Vec3::Y, Vec3::NEG_Z, (right, ahead), WORLD);
    let mut out = Vec::new();
    // on its fingertips: there, walking, marbles, drumming
    for (at, step, k, walked, spot) in [
        (0, Enter, 0.60, 0.0, Vec3::ZERO), (0, Strike, 0.40, 2.6, Vec3::ZERO), (5, Warn, 0.93, 0.0, Vec3::ZERO), (5, Strike, 0.02, 0.0, Vec3::ZERO), (2, Warn, 0.66, 0.0, on(2.0, 12.0)), (2, Strike, 0.70, 0.0, on(2.0, 12.0)),
    ] {
        out.push(Fight { extra: walked, spot, aim: on(0.0, 13.0), ..new(0, at, step, k) });
    }
    // between finger and thumb
    for (step, k) in [(Enter, 0.42), (Enter, 0.62), (Warn, 0.50), (Strike, 0.02)] {
        out.push(Fight { mark: Vec3::X, ..new(1, 0, step, k) });
    }
    // the fist: shut; one finger over him; down; two have had enough
    for (at, step, k, gone) in [(0, Enter, 0.95, 0), (1, Warn, 0.70, 0), (1, Strike, 0.60, 0), (3, Warn, 0.40, 0b00110)] {
        out.push(Fight { spot: on(4.0, 2.0), aim: Vec3::NEG_Z, out: gone, who: 2, when: -9.0, ..new(2, at, step, k) });
    }
    // the last of it
    for c in [3.4, 12.85, 13.55, 20.2] {
        let enter = hand::PHASES[3].enter;
        let mut f = new(3, 0, if c < enter { Enter } else { Strike }, 0.0);
        (f.clock, f.t, f.spot, f.aim, f.mark) = (c, if c < enter { c } else { c - enter }, Vec3::Y, Vec3::NEG_Z, Vec3::Y);
        out.push(f);
    }
    debug_assert!(out.iter().all(|f| farewell::clock(f) <= farewell::LASTS));
    out
}
