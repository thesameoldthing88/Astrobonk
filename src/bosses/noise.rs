//! What a boss sounds like. A step of its fight has a line of sounds to go with it, as a step of a
//! dance has ([`score`]), and what has been coming down lands with one ([`lands`]); every machine
//! plays them off the fight it is looking at ([`listen`]), so whoever has his eyes on the horde
//! hears what the thing behind him is about to do. (The throats of the ones that have one, and the
//! hum of the Judge's light, are `foley::hear_the_bosses`.)
//!
//! Below that, the recipes for what nobody has recorded yet. Every one of them is made up out of
//! the band's own instruments, or out of something else that falls over in this game, played an
//! octave down behind a wall.

use super::*;
use crate::bank::{any, held, struck};
use crate::foley::Going;
use crate::synth::*;
use std::collections::HashMap;

// ─── what goes with a fight ─────────────────────────────────────────────────

/// Where something is heard: where it stands itself, or one of the two places in its fight.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    It,
    Aim,
    Mark,
}
use At::*;

/// One sound: how many seconds into the step, which, how many decibels and semitones more than its
/// row says, and where.
type Note = (f32, Sfx, f32, f32, At);

/// The lullaby, a beat to a place, in semitones over middle C: "My Bonnie lies over the ocean, my
/// Bonnie lies..." It is what the Ballerina turns to.
const VERSE: [Option<i8>; 16] = [
    Some(7), Some(16), Some(14), Some(12), Some(14), Some(12), Some(9), Some(7),
    Some(4), None, None, None, Some(7), Some(16), Some(14), Some(12),
];
/// The same for twelve helmets: they have closed up the rest, and get back to where it begins.
const ROUND: [i8; WORM_SEGMENTS] = [7, 16, 14, 12, 14, 12, 9, 7, 4, 0, 2, 4];
/// "Bring back, bring back, oh bring back my Bonnie to": beats, and semitones over middle C. It
/// ends there (`score`): the last note is not ours to play.
const CHORUS: [(f32, i8); 10] = [(0.0, 7), (3.0, 12), (6.0, 9), (9.0, 14), (12.0, 11), (13.0, 11), (14.0, 11), (15.0, 11), (16.0, 9), (17.0, 11)];

/// With the sun gone in: the third and the sixth go flat (`score::darken`).
fn dark(note: i8) -> f32 {
    note as f32 - if matches!(note.rem_euclid(12), 4 | 9) { 1.0 } else { 0.0 }
}

/// What is to be heard of the step that has just begun.
fn score(kind: BossKind, f: &Fight, out: &mut Vec<Note>) {
    use Does::*;
    let whole = f.whole(kind);
    let mut every = |from: f32, gap: f32, to: f32, note: &dyn Fn(f32) -> Note| {
        let mut t = from;
        while t < to && out.len() < 64 {
            out.push(note(t));
            t += gap;
        }
    };
    match (kind, f.step, f.does(kind)) {
        // ---- the Moon's two, and what everybody does the same way
        (_, Step::Strike, Spray) => out.push((0.0, Sfx::Boom, -3.0, 5.0, It)),
        (_, Step::Strike, Rush) => out.extend([(0.0, Sfx::Whoosh, 9.0, -7.0, It), (0.05, Sfx::Grind, 1.0, -4.0, It)]),
        // ---- the Craterpillar
        // (from under the ground; and the blow is its fanfare's too: `bosses::stroke`)
        (BossKind::Craterpillar, Step::Enter, _) if f.phase == 0 => {
            every(0.0, 0.19, worm::STROKE - 0.1, &|t| (t, Sfx::Boom, -12.0 + 10.0 * t / worm::STROKE, -11.0 + 5.0 * t / worm::STROKE, It));
            out.extend([(worm::STROKE, Sfx::Slam, 6.0, -5.0, It), (worm::STROKE + 0.03, Sfx::Boom, 3.0, -8.0, It), (worm::TOPPLES.1, Sfx::Slam, 4.0, -2.0, It)]);
        }
        (BossKind::Craterpillar, Step::Enter, _) if f.phase == 1 => out.push((whole * 0.55, Sfx::Slam, 0.0, -2.0, It)),
        // (out of the ground one after another, like corks)
        (BossKind::Craterpillar, Step::Enter, _) => every(0.75, 0.10, 0.75 + 0.10 * WORM_SEGMENTS as f32, &|t| (t, Sfx::Kill, 3.0, (t - 0.75) * 7.0 - 5.0, It)),
        (_, Step::Strike, Charge) => out.extend([(0.0, Sfx::Whoosh, 9.0, -9.0, It), (0.0, Sfx::Grind, 0.0, -8.0, It)]),
        (_, Step::Strike, Coil) => every(0.1, 0.55, whole - 0.3, &|t| (t, Sfx::Slide, 1.0 + 2.0 * t / whole, -8.0 + 2.5 * t, Aim)),
        // under the ground it is a thing that gets nearer
        (_, Step::Warn, Bloom) => every(0.0, 0.21, whole - 0.1, &|t| (t, Sfx::Boom, -13.0 + 9.0 * t / whole, -10.0 + 4.0 * t / whole, Aim)),
        (_, Step::Strike, Bloom) => out.push((1.5, Sfx::Slam, -4.0, 2.0, It)),
        // its head is in the ground up to the ears, and it pulls
        (_, Step::Strike, Stuck) => every(0.25, 1.2, whole - 0.6, &|t| (t, Sfx::Slide, 3.0, -2.0 + 3.0 * (t / whole), It)),
        (_, Step::Rest, Stuck) => out.push((0.1, Sfx::Boom, -4.0, 4.0, It)),
        // ---- the Judge
        (_, Step::Warn, Verdict) => out.push((0.0, Sfx::Flashlight, 5.0, -5.0, It)),
        (_, Step::Warn, Jury) => every(0.0, 0.30, whole * 0.9, &|t| (t, Sfx::Tally, 12.0, -7.0 + 5.0 * t / whole, Aim)),
        (_, Step::Strike, Objection) => out.extend([(0.0, Sfx::Stamp, 6.0, -5.0, It), (0.02, Sfx::Boom, -3.0, 5.0, It)]),
        // three times stone on stone; and order
        (BossKind::Anubot, Step::Enter, _) if f.phase == 0 => {
            out.extend(judge::HEAVES.0.iter().flat_map(|&t| [(t, Sfx::Slam, -4.0, -9.0, It), (t + 0.02, Sfx::Grind, 3.0, -12.0, It)]));
            out.extend([(judge::STROKE, Sfx::Gavel, 7.0, -1.0, It), (judge::STROKE, Sfx::Slam, 4.0, -5.0, It)]);
        }
        (BossKind::Anubot, Step::Enter, _) if f.phase == 1 => out.push((0.2, Sfx::Gavel, 1.0, -2.0, It)),
        (BossKind::Anubot, Step::Enter, _) if f.phase == 2 => every(0.3, 0.45, whole, &|t| (t, Sfx::Slam, -6.0 + 2.5 * t, -8.0, Aim)),
        // ---- the Welcome Committee: a fan, a good deal of nylon, and joy
        (BossKind::WelcomeCommittee, Step::Enter, _) if f.phase == 0 => out.extend([(0.0, Sfx::Whoosh, 9.0, -9.0, It), (0.5, Sfx::Slide, 4.0, 3.0, It), (1.2, Sfx::Slide, 3.0, 7.0, It)]),
        (BossKind::WelcomeCommittee, Step::Enter, _) => {
            out.extend([(0.10, Sfx::Whoopee, 0.0, -3.0, It), (0.55, Sfx::Whoopee, 1.0, -6.0, It), (0.95, Sfx::Whoopee, 2.0, -10.0, It), (1.35, Sfx::Slam, -7.0, 6.0, It)]);
        }
        (_, Step::Warn, Slap) => out.push((0.0, Sfx::Slide, 3.0, 2.0, It)),
        (_, Step::Warn, Whirl) => every(0.0, 0.26, whole, &|t| (t, Sfx::Whoosh, 1.0 + 6.0 * t / whole, -9.0 + 6.0 * t / whole, It)),
        (_, Step::Strike, Whirl) => every(0.0, 0.33, whole - 0.2, &|t| (t, Sfx::Whoosh, 9.0 - 3.0 * t, -2.0 - 3.0 * t, It)),
        (_, Step::Strike, Snake) => every(0.0, 0.46, whole, &|t| (t, Sfx::Slide, 4.0, if (t / 0.46).round() as i32 % 2 == 0 { -5.0 } else { -2.0 }, It)),
        (_, Step::Warn, StandUp) => every(0.1, 0.24, whole, &|t| (t, Sfx::Whoosh, -1.0 + 8.0 * t / whole, -8.0 + 9.0 * t / whole, Aim)),
        // ---- Prospector-9: he found something
        (BossKind::Prospector9, Step::Enter, _) => every(0.0, 0.24, whole, &|t| (t, Sfx::Grind, 1.0, -9.0 + 2.0 * t, It)),
        (_, Step::Warn, Dig | Through) => every(0.0, 0.20, whole, &|t| (t, Sfx::Grind, 3.0, -4.0 - 5.0 * t / whole, It)),
        (_, Step::Strike, Dig) => every(0.0, 0.26, whole, &|t| (t, Sfx::Grind, -2.0, -10.0, It)),
        (_, Step::Warn, ComeUp) => every(0.0, 0.15, whole, &|t| (t, Sfx::Grind, 7.0 * t / whole - 1.0, -10.0 + 8.0 * t / whole, Aim)),
        (_, Step::Strike, Through) => out.extend([(0.0, Sfx::Boom, 0.0, -6.0, Mark), (whole * 0.6, Sfx::Slam, 1.0, -2.0, Aim)]),
        // (he has run hot, and there he stands)
        (_, Step::Rest, Through) => every(0.4, 1.7, whole - 1.0, &|t| (t, Sfx::Frost, 6.0, -5.0, It)),
        // ---- the Party Line
        (BossKind::PartyLine, Step::Enter, _) if f.phase == 0 => out.push((0.1, Sfx::PhoneRing, -2.0, 0.0, It)),
        // (it has you on hold, and there is music)
        (BossKind::PartyLine, Step::Enter, _) => every(0.1, 0.19, whole - 0.1, &|t| (t, Sfx::Comb, -4.0, 12.0 + [0.0, 4.0, 7.0, 12.0][((t - 0.1) / 0.19).round() as usize % 4], It)),
        (_, Step::Warn, Ring) => out.push((0.0, Sfx::PhoneRing, 0.0, 0.0, It)),
        (_, Step::Strike, Ring) => out.push((0.0, Sfx::Slam, -7.0, 6.0, It)),
        (_, Step::Strike, Lit) => out.push((0.0, Sfx::Flashlight, 5.0, 3.0, It)),
        // it is here, and then it rings over there
        (_, Step::Strike, Hop) => out.extend([(0.0, Sfx::Blink, -3.0, -5.0, Mark), (0.12, Sfx::PhoneRing, -5.0, 2.0, Aim)]),
        (_, Step::Strike, Surprised) => out.extend([(0.0, Sfx::PickUp, 2.0, 0.0, It), (0.35, Sfx::Whine, -6.0, 5.0, It)]),
        // ---- the Ballerina
        (BossKind::Ballerina, Step::Enter, _) if f.phase == 0 => every(0.1, 0.26, whole - 0.2, &|t| (t, Sfx::Tally, 9.0, -9.0, It)),
        // (her spring slips a tooth)
        (BossKind::Ballerina, Step::Enter, _) => every(0.05, 0.075, 0.75, &|t| (t, Sfx::Tally, 11.0, -3.0 - 9.0 * t, It)),
        (_, Step::Strike, Dance) => {
            let note = whole / (whole / super::ballerina::NOTE).round().max(1.0);
            out.extend(VERSE.iter().enumerate().take((whole / note).round() as usize).filter_map(|(i, n)| Some((i as f32 * note, Sfx::Comb, 1.0, dark((*n)?), It))));
            // ...and her skirt, which is a saw
            let turns = (whole / 0.37) as usize;
            out.extend((0..turns).map(|i| (i as f32 * 0.37, Sfx::Whoosh, 3.0, 5.0, It)));
        }
        (_, Step::Warn, Look) => out.push((0.0, Sfx::Tally, 13.0, -12.0, It)),
        (_, Step::Warn, Leap) => out.push((whole * 0.22, Sfx::Whoosh, 9.0, -3.0, It)),
        (_, Step::Strike, Lost) => out.extend([(0.5, Sfx::Comb, -5.0, 14.0, It), (0.9, Sfx::Comb, -6.0, 11.0, It)]),
        // ---- the Hollow Cosmonaut. He has not made a sound since the day he got here, but he is
        // heavy, and there is a set in his helmet
        (_, Step::Strike, Listen) if f.phase == 0 => out.extend([(1.0, Sfx::RadioOn, 3.0, -5.0, It), (whole - 0.35, Sfx::RadioOff, 3.0, -5.0, It)]),
        // is there anybody there, is there anybody there
        (_, Step::Warn, Call) => every(whole - 0.66, 0.22, whole, &|t| (t, Sfx::Ping, 11.0, -9.0, It)),
        (_, Step::Strike, Call) => out.push((0.0, Sfx::Slam, -7.0, -3.0, It)),
        (BossKind::HollowCosmonaut, Step::Enter, _) if f.phase == 1 => out.push((super::cosmonaut::RIPS.0, Sfx::Rip, 0.0, 0.0, Aim)),
        // His heart. Three beats that climb, so that everybody hears the fourth coming; and on the
        // fourth the ground lets go
        (_, Step::Warn, Fall) => every(0.0, super::cosmonaut::BEAT, whole - 0.05, &|t| {
            let n = (t / super::cosmonaut::BEAT).round();
            (t, Sfx::Heart, -5.0 + 2.5 * n, 2.0 * n, It)
        }),
        (_, Step::Strike, Fall) => out.extend([(0.0, Sfx::Heart, 2.0, -5.0, It), (0.0, Sfx::Whoosh, 9.0, -11.0, It)]),
        // (he turns round to somebody, one boot after the other)
        (BossKind::HollowCosmonaut, Step::Enter, _) if f.phase == 3 && f.extra.abs() > 0.4 => {
            out.extend([1.05, 1.48, 1.91, 2.34].map(|t| (t, Sfx::Tread, -9.0, 2.0, It)));
        }
        // ---- the Goalie: a machine that would like your money, and has something for you
        (BossKind::TheGoalie, Step::Enter, _) => out.extend([(0.1, Sfx::Vend, 0.0, -3.0, It), (0.75, Sfx::Caught, 0.0, -4.0, It), (1.1, Sfx::Caught, 2.0, -7.0, It)]),
        (_, Step::Warn, Serves) => out.push((0.0, Sfx::Vend, 1.0, 0.0, It)),
        (_, Step::Strike, Serves) => out.extend([(0.0, Sfx::Whoosh, 9.0, 0.0, It), (0.02, Sfx::Caught, 1.0, 5.0, It)]),
        (_, Step::Warn, Drops) => out.push((whole * 0.25, Sfx::Whoosh, 5.0, -7.0, It)),
        (_, Step::Strike, OutOfOrder) => out.extend([(0.0, Sfx::Caught, 5.0, -7.0, It), (0.34, Sfx::Slam, 1.0, -3.0, It), (0.40, Sfx::Vend, 0.0, -7.0, It), (1.3, Sfx::Vend, -4.0, -11.0, It)]),
        // ---- the Snowman: a thump at a time
        (BossKind::TheSnowman, Step::Enter, _) if f.phase == 0 => out.extend([(0.05, Sfx::SnowHead, 0.0, 3.0, It), (0.45, Sfx::Slam, -4.0, 3.0, It), (1.1, Sfx::Slide, 0.0, 6.0, It)]),
        (BossKind::TheSnowman, Step::Enter, _) => out.extend([(0.45, Sfx::Slam, 1.0, -4.0, Mark), (0.5, Sfx::SnowHead, 2.0, -5.0, Mark)]),
        (_, Step::Strike, Hops) => every(0.0, 0.62, whole - 0.2, &|t| (t, Sfx::Slam, -13.0, 5.0, It)),
        (_, Step::Warn, Throws) => out.extend([(0.25, Sfx::Slide, 0.0, 4.0, It), (whole * 0.9, Sfx::Whoosh, 9.0, -4.0, It)]),
        // (off it goes; and a good while later the sound of it comes up behind you)
        (_, Step::Strike, Throws) => out.extend([(0.0, Sfx::SnowHead, 0.0, 2.0, It), (whole - 2.3, Sfx::SnowHead, -5.0, -3.0, It), (whole - 1.1, Sfx::SnowHead, 1.0, -5.0, It)]),
        (_, Step::Rest, Throws) => out.extend([(0.0, Sfx::Caught, 1.0, -5.0, It), (0.72, Sfx::Slam, -6.0, 5.0, It)]),
        (_, Step::Warn, Flops) => out.push((whole * 0.42, Sfx::Whoosh, 9.0, -8.0, It)),
        (_, Step::Strike, Tugs) => every(0.15, 1.2, whole, &|t| (t, Sfx::Slide, 1.0, -6.0 + 2.0 * t, It)),
        (_, Step::Strike, Tumbles) => out.push((0.0, Sfx::SnowHead, 1.0, 4.0, It)),
        // ---- the Resurfacer. Four lamps, one after the other; and on the stroke, its horn
        (BossKind::TheResurfacer, Step::Enter, _) if f.phase == 0 => {
            use super::resurfacer::STROKE;
            every(0.0, STROKE * 0.2, STROKE * 0.75, &|t| (t, Sfx::LightsOut, -2.0, -2.0 * (t / STROKE * 5.0).round(), It));
            out.extend([(STROKE, Sfx::Horn, 2.0, 0.0, It), (STROKE, Sfx::Slam, 3.0, -6.0, It)]);
        }
        (BossKind::TheResurfacer, Step::Enter, _) if f.phase == 1 => every(0.0, 0.4, 1.5, &|t| (t, Sfx::LightsOut, 1.0, -3.0 * (t / 0.4).round(), It)),
        (BossKind::TheResurfacer, Step::Enter, _) => out.extend([(0.1, Sfx::Horn, -4.0, -3.0, It), (0.4, Sfx::LightsOut, -2.0, 4.0, It)]),
        // twenty, nineteen, eighteen. The last five of them climb
        (_, Step::Strike, Hunts) => every(0.0, 1.0, whole - 0.5, &|t| {
            let left = (whole - t).round();
            (t, Sfx::BoardTick, if left <= 5.0 { 4.0 } else { -3.0 }, if left <= 5.0 { 2.0 * (6.0 - left) } else { 0.0 }, It)
        }),
        (_, Step::Warn, Rockets) => out.push((0.0, Sfx::Horn, 2.0, 0.0, It)),
        (_, Step::Warn, Surge) => out.push((0.0, Sfx::Horn, -5.0, 4.0, It)),
        (_, Step::Strike, Surge | Rockets) => out.extend([(0.0, Sfx::Whoosh, 9.0, -7.0, It), (0.0, Sfx::Rocket, -2.0, -5.0, It)]),
        (_, Step::Strike, Axle) => out.extend([(0.0, Sfx::IceGoes, 2.0, -4.0, It), (0.1, Sfx::Slam, 3.0, -5.0, It), (0.7, Sfx::Grind, -2.0, 3.0, It), (1.8, Sfx::Grind, -3.0, 4.0, It), (2.9, Sfx::Grind, -4.0, 2.0, It)]),
        (_, Step::Warn, Tips) => out.extend([(0.0, Sfx::Grind, 0.0, -9.0, It), (whole * 0.6, Sfx::Slide, 3.0, -7.0, It)]),
        (_, Step::Strike, Tips) => out.extend([(0.0, Sfx::SnowHead, 5.0, -8.0, It), (0.0, Sfx::Slam, 2.0, -6.0, It)]),
        // (now it is the horn of a rink)
        (_, Step::Strike, Scored) => out.extend([(0.05, Sfx::Horn, 4.0, 0.0, Aim), (0.0, Sfx::Slam, 0.0, 2.0, Aim)]),
        (_, Step::Strike, Clean) => out.push((3.4, Sfx::Horn, -9.0, 7.0, It)),
        // (one knee, the other, and then all of him)
        (_, Step::Warn, Kneel) => out.extend([(1.5, Sfx::Tread, -5.0, 0.0, It), (2.7, Sfx::Tread, -4.0, -2.0, It), (4.0, Sfx::Tread, -9.0, 3.0, It)]),
        (_, Step::Strike, Leave) => {
            use super::cosmonaut::{LAMP, LEAVES, LIFTS};
            out.extend([(0.0, Sfx::PickUp, 3.0, -3.0, It), (LAMP, Sfx::Flashlight, 4.0, -4.0, It)]);
            // The music box, all of its notes but the last; and its spring is running down
            let (from, to) = (LIFTS + 0.2, LEAVES - 1.6);
            out.extend(CHORUS.map(|(b, n)| {
                let k = b / 17.0;
                (from + (to - from) * k * (0.86 + 0.14 * k), Sfx::Comb, 4.0 - 3.0 * k, n as f32 + 12.0, It)
            }));
        }
        _ => {}
    }
}

/// What has been coming down is there.
fn lands(kind: BossKind, f: &Fight, out: &mut Vec<Note>) {
    use Does::*;
    if f.step == Step::Strike {
        match f.does(kind) {
            Coil => out.push((0.0, Sfx::Slam, 0.0, 2.0, Aim)),
            Hop => out.extend([(0.0, Sfx::Slam, -2.0, 4.0, Aim), (0.0, Sfx::Ping, 8.0, -8.0, Aim)]),
            _ => {}
        }
    }
    if f.step != Step::Warn {
        return;
    }
    match f.does(kind) {
        Stomp => out.push((0.0, Sfx::Slam, 0.0, 2.0, It)),
        Bloom => out.extend([(0.0, Sfx::Slam, 3.0, -3.0, Aim), (0.0, Sfx::Boom, 0.0, -5.0, Aim)]),
        Gavel => out.push((0.0, Sfx::Gavel, 0.0, 0.0, It)),
        Jury => out.push((0.0, Sfx::Gavel, -1.0, 3.0, Aim)),
        Walk => out.push((0.0, Sfx::Tread, 0.0, 0.0, Aim)),
        Drops => out.extend([(0.0, Sfx::Slam, -2.0, 4.0, It), (0.05, Sfx::SkateStop, 5.0, -4.0, It)]),
        Flops => out.extend([(0.0, Sfx::Slam, 2.0, -4.0, It), (0.0, Sfx::SnowHead, 4.0, -3.0, It)]),
        Slap => out.extend([(0.0, Sfx::Slam, -4.0, 7.0, It), (0.0, Sfx::Whoosh, 9.0, 1.0, It)]),
        StandUp => out.extend([(0.0, Sfx::Slam, 0.0, 3.0, Aim), (0.05, Sfx::Whoopee, 0.0, 6.0, Aim)]),
        ComeUp => out.extend([(0.0, Sfx::Slam, 1.0, 0.0, Aim), (0.0, Sfx::Boom, -2.0, -3.0, Aim)]),
        Leap => out.extend([(0.0, Sfx::Slam, 0.0, 4.0, Aim), (0.0, Sfx::Ping, 9.0, -4.0, Aim)]),
        _ => {}
    }
}

/// What goes on for as long as something does: how often, and what it is that time.
fn again(kind: BossKind, f: &Fight) -> Option<(f32, Note)> {
    match (f.step, f.does(kind)) {
        // Hoo. Hoo, hoo.
        (Step::Strike, Does::Alone) => Some((2.3, (0.8, Sfx::Sob, 0.0, 0.0, It))),
        // A telephone, a long way down inside of a helmet, for as long as it takes. It is the only
        // thing on the planet that makes a sound
        (Step::Strike, Does::Wait) => Some((super::cosmonaut::RINGS.1, (super::cosmonaut::RINGS.0, Sfx::PhoneRing, -11.0, -5.0, It))),
        _ => None,
    }
}

/// What this machine has played of a boss's step already.
pub struct Playing {
    fight: Fight,
    notes: Vec<Note>,
    /// Seconds into the step that have been played.
    at: f32,
    /// How much of it was left, last time (`cosmonaut`: how clear his picture is).
    hp: f32,
}

/// Every machine: the sounds that go with what each of them is doing, as it does it.
#[allow(clippy::type_complexity)]
pub fn listen(
    planet: Option<Res<CurrentPlanet>>,
    fights: Query<(Entity, &Boss, &Fight, &Enemy, &Transform)>,
    parts: Query<(Entity, &Part)>,
    going: Going,
    mut out: MessageWriter<SfxAt>,
    (mut playing, mut down): (Local<HashMap<Entity, Playing>>, Local<HashMap<Entity, bool>>),
) {
    let Some(planet) = planet.filter(|_| going.live()) else { return };
    playing.retain(|id, _| fights.contains(*id));
    down.retain(|id, _| parts.contains(*id));
    let mut now: Vec<Note> = Vec::new();
    for (id, b, f, e, tf) in &fights {
        let was = playing.remove(&id);
        now.clear();
        let mut p = match was {
            Some(p) if p.fight.stamp() == f.stamp() => p,
            was => {
                // (a blow that was called off by the end of a fight does not land)
                if let Some(old) = was.as_ref().filter(|old| f.step != Step::Enter && old.fight.left(b.kind) < 0.15) {
                    let old = &old.fight;
                    lands(b.kind, old, &mut now);
                    for n in now.drain(..) {
                        say(&mut out, &n, old, e.dir, tf, &planet);
                    }
                }
                let mut notes = Vec::new();
                score(b.kind, f, &mut notes);
                // (whoever comes in the middle of it has missed the beginning)
                Playing { fight: *f, notes, at: if f.t < 0.25 { -1.0 } else { f.t }, hp: e.hp }
            }
        };
        now.extend(p.notes.iter().filter(|n| n.0 > p.at && n.0 <= f.t));
        if let Some((gap, note)) = again(b.kind, f) {
            let nth = |t: f32| ((t - note.0) / gap).floor();
            if f.t >= note.0 && nth(f.t) > nth(p.at) {
                now.push(note);
            }
        }
        // one more of them off his legs, and a line of his picture comes back
        if b.kind == BossKind::HollowCosmonaut && f.phase == 1 && e.hp < p.hp - 0.002 * e.max_hp {
            now.push((0.0, Sfx::RadioOn, 4.0, 4.0, It));
        }
        for n in now.drain(..) {
            say(&mut out, &n, f, e.dir, tf, &planet);
        }
        (p.fight, p.at, p.hp) = (*f, p.at.max(f.t), e.hp);
        playing.insert(id, p);
    }
    for (id, p) in &parts {
        let is = match p.role {
            Role::Body => continue,
            // he has come down on his note
            Role::Choir => p.from == p.to,
            Role::Shaft => p.threat().is_some_and(|th| th.left <= 0.0),
        };
        if down.insert(id, is) == Some(false) && is {
            let at = planet.surface_point(p.to) + p.to;
            out.write(match p.role {
                Role::Choir => SfxAt { pitch: ROUND[p.idx as usize % WORM_SEGMENTS] as f32 - 7.0, ..SfxAt::new(Sfx::Aah, at) },
                _ => SfxAt { db: 5.0, pitch: -7.0, ..SfxAt::new(Sfx::Rocket, at) },
            });
        }
    }
}

fn say(out: &mut MessageWriter<SfxAt>, n: &Note, f: &Fight, dir: Vec3, tf: &Transform, planet: &CurrentPlanet) {
    let on = |d: Vec3| planet.surface_point(d) + d;
    let pos = match n.4 {
        It if f.phase == 3 => tf.translation,
        It => on(dir),
        Aim => on(f.aim),
        Mark => on(f.mark),
    };
    out.write(SfxAt { sfx: n.1, pos, db: n.2, pitch: n.3, by: None });
}

// ─── recipes ────────────────────────────────────────────────────────────────

/// A bell on a telephone: thin, hard, and it does not last.
const GONG: [Mode; 5] = [Mode(1.0, 1.0, 0.55), Mode(1.005, 0.6, 0.48), Mode(2.76, 0.45, 0.30), Mode(5.40, 0.28, 0.16), Mode(8.93, 0.10, 0.06)];
const BAKELITE: [Mode; 4] = [Mode(1.0, 1.0, 0.045), Mode(2.31, 0.5, 0.030), Mode(3.87, 0.3, 0.018), Mode(6.1, 0.12, 0.010)];
/// One tooth of a comb (as in `sfx`).
const TEETH: [Mode; 4] = [Mode(1.0, 1.0, 1.0), Mode(2.0, 0.10, 0.5), Mode(6.27, 0.16, 0.10), Mode(17.5, 0.05, 0.02)];

/// The weight under something: a low sine falling from `hi` to `lo`, driven hard enough that its
/// harmonics still say "heavy" through a laptop that has never heard of 50 Hz.
fn thump(secs: f32, hi: f32, lo: f32, speed: f32, t60: f32) -> Vec<f32> {
    let mut o = Osc::default();
    sound(secs, |t| {
        let x = o.sine(lo + (hi - lo) * (-t / speed).exp()) * ramp(t, 0.004) * fall(t, t60);
        warm(x * 2.6 + 0.3 * x * x.abs()) * 0.8
    })
}

/// What a low thing knocks on: the skin of a drum, or the crust of a moon. A laptop does not know
/// what 50 Hz is; this it hears, and an ear hangs the rest underneath it by itself.
fn skin(secs: f32, f: f32, speed: f32, t60: f32) -> Vec<f32> {
    let (mut a, mut b, mut c) = (Osc::default(), Osc::default(), Osc::default());
    sound(secs, |t| {
        let f = f * (1.0 + 0.55 * (-t / speed).exp());
        warm((a.sine(f) + 0.45 * b.sine(f * 1.59) + 0.25 * c.sine(f * 2.14)) * ramp(t, 0.004) * fall(t, t60) * 1.4)
    })
}

/// The same thing, at another speed.
fn turned(t: &Take, rate: f32, secs: f32) -> Take {
    let mut out = Take::new((t.frames() as f32 / SR / rate).min(secs));
    for i in 0..out.frames() {
        let at = i as f32 * rate;
        let k = (at as usize).max(1);
        if k + 3 >= t.frames() {
            break;
        }
        out.l[i] = hermite(t.l[k - 1], t.l[k], t.l[k + 1], t.l[k + 2], at.fract());
        out.r[i] = hermite(t.r[k - 1], t.r[k], t.r[k + 1], t.r[k + 2], at.fract());
    }
    out
}

/// Two bells and a hammer that goes between them: two short ones and a breath. That is how it
/// rang where it comes from.
pub fn phone(v: u32) -> Take {
    let mut t = Take::new(1.55);
    for burst in 0..2 {
        for i in 0..9u32 {
            let note = [87.0, 90.0][i as usize % 2];
            let at = 0.50 * burst as f32 + 0.043 * i as f32;
            let g = if i == 0 { 1.0 } else { 0.72 };
            let pan = [-0.25, 0.25][i as usize % 2];
            t.add(&Strike { f: hz(note), modes: &GONG, mallet: 0.10, drop: 0.0, drop_ms: 1.0 }.ring(0.5), at, 0.30 * g, pan);
            if let Some(bar) = struck("i_glock", note, 0.45, v + i) {
                t.lay(&bar.loud(-24.0).swung(pan), at, 1.0);
            }
        }
        // (the box it hangs in)
        t.add(&thump(0.18, 210.0, 130.0, 0.02, 0.12), 0.50 * burst as f32, 0.20, 0.0);
    }
    t.fade(0.0, 0.2)
}

/// Off its hook; and then the line, open, and a very long way down it.
pub fn pick_up(v: u32) -> Take {
    let mut r = Rand::new(8100 + v);
    let mut t = Take::new(0.95);
    let knock = |f: f32| Strike { f, modes: &BAKELITE, mallet: 0.15, drop: 0.2, drop_ms: 5.0 }.ring(0.09);
    t.add(&knock(r.range(780.0, 860.0)), 0.0, 1.0, -0.1);
    t.add(&knock(r.range(1180.0, 1290.0)), 0.062, 0.6, 0.12);
    t.add(&Strike { f: hz(87.0), modes: &GONG, mallet: 0.4, drop: 0.0, drop_ms: 1.0 }.ring(0.3), 0.070, 0.10, 0.0);
    let (mut a, mut b, mut tone) = (Svf::default(), Svf::default(), Osc::default());
    let line = sound(0.85, |t| {
        let hiss = b.run(a.run(r.noise(), 420.0, 0.7).hp, 2600.0, 0.7).lp;
        let pop = if r.unit() > 0.9994 { r.noise() * 3.0 } else { 0.0 };
        (hiss * 0.16 + pop * 0.4 + tone.sine(425.0) * 0.055) * ramp(t, 0.03) * (1.0 - ramp(t - 0.45, 0.4))
    });
    t.add(&line, 0.10, 1.0, 0.0);
    t
}

/// A foot comes down on the other side of a wall, and it is an octave larger than any foot is.
pub fn tread(v: u32) -> Take {
    let mut r = Rand::new(8200 + v);
    let mut t = Take::new(1.7);
    if let Some(slam) = any("slam", v) {
        let (mut a, mut b) = (Pole::default(), Pole::default());
        t.lay(&turned(&slam, 0.5, 1.6).each(|_, l, r| (a.lp(l, 1400.0), b.lp(r, 1400.0))).loud(-13.0), 0.0, 1.0);
    }
    t.add(&thump(1.2, r.range(84.0, 92.0), 38.0, 0.05, 0.85), 0.0, 0.25, 0.0);
    // (the ground gives, under a boot)
    t.add(&skin(0.34, r.range(196.0, 222.0), 0.02, 0.28), 0.0, 0.44, 0.0);
    let mut f = Svf::default();
    let crust = sound(0.34, |t| f.run(r.noise(), 900.0 * (-t / 0.09).exp() + 330.0, 1.1).bp * ramp(t, 0.002) * fall(t, 0.30) * 0.55);
    t.add(&crust, 0.0, 1.0, 0.0);
    // what was lying about there settles
    let mut f = Svf::default();
    let dust = sound(1.5, |t| f.run(r.noise(), 1400.0 * (-t / 0.5).exp() + 260.0, 0.7).lp * ramp(t, 0.03) * fall(t, 1.2) * 0.13);
    t.add(&dust, 0.05, 1.0, 0.0);
    t.fade(0.0, 0.3)
}

/// Lub, dub.
pub fn heart(_: u32) -> Take {
    let mut t = Take::new(0.95);
    let mut a = Pole::default();
    let mut beat = thump(0.42, 118.0, 46.0, 0.030, 0.36);
    beat.iter_mut().for_each(|x| *x = a.lp(*x, 520.0));
    t.add(&beat, 0.0, 0.70, 0.0);
    t.add(&skin(0.42, 245.0, 0.018, 0.22), 0.0, 0.75, 0.0);
    let mut a = Pole::default();
    let mut beat = thump(0.34, 150.0, 58.0, 0.026, 0.26);
    beat.iter_mut().for_each(|x| *x = a.lp(*x, 620.0));
    t.add(&beat, 0.27, 0.50, 0.0);
    t.add(&skin(0.34, 292.0, 0.018, 0.16), 0.27, 0.55, 0.0);
    // the leather of the harness, on the first of them
    let (mut r, mut f) = (Rand::new(8300), Svf::default());
    t.add(&sound(0.10, |t| f.run(r.noise(), 900.0, 2.0).bp * ramp(t, 0.004) * fall(t, 0.07) * 0.16), 0.0, 1.0, 0.0);
    t
}

/// One tooth of the comb, middle C: whoever plays it says how far up from there.
pub fn comb(v: u32) -> Take {
    let low = struck("i_box", 60.0, 2.8, v);
    let mut t = Take::new(2.8);
    match low {
        Some(x) => t.lay(&x.loud(-18.0), 0.0, 1.0),
        None => t.add(&Strike { f: hz(60.0), modes: &TEETH.map(|m| Mode(m.0, m.1, m.2 * 1.5)), mallet: 0.12, drop: 0.0, drop_ms: 1.0 }.ring(2.6), 0.0, 0.5, 0.0),
    }
    // a pin catches the tooth before it lets go of it
    let (mut r, mut f) = (Rand::new(8400 + v), Svf::default());
    t.add(&sound(0.012, |t| f.run(r.noise(), 5200.0, 1.0).bp * fall(t, 0.008)), 0.0, 0.10, 0.0);
    t.fade(0.0, 0.4)
}

/// A helmet with its mouth open: the G over middle C.
pub fn aah(v: u32) -> Take {
    if let Some(sung) = held("i_choir", 67.0, 0.30, 0.34, v) {
        return sung.fade(0.012, 0.0);
    }
    let (mut o, mut mouth, mut air) = (Osc::default(), Throat::default(), Rand::new(8500 + v));
    let f = hz(67.0);
    let line = sound(0.62, |t| {
        let shake = 1.0 + 0.012 * ramp(t - 0.12, 0.1) * (t * 6.1 * std::f32::consts::TAU).sin();
        let x = o.saw(f * shake * (1.0 - 0.05 * fall(t, 0.05))) + 0.06 * air.noise();
        mouth.say(x, &OO, &AH, ramp(t, 0.09)) * ramp(t, 0.018) * (1.0 - ramp(t - 0.28, 0.30)).powi(2)
    });
    Take::mono(line)
}

/// The air comes apart along a seam, and there is a set on the other side of it that nobody has
/// switched off.
pub fn rip(v: u32) -> Take {
    let mut r = Rand::new(8600 + v);
    let mut t = Take::new(2.3);
    let (mut f, mut gate, mut next) = (Svf::default(), 0.0f32, 0.0f32);
    let seam = sound(1.0, |t| {
        // thread after thread, faster and faster
        next -= 1.0 / SR;
        if next <= 0.0 {
            next = r.range(0.4, 1.4) / (34.0 + 210.0 * t);
            gate = 1.0;
        }
        gate *= 1.0 - 1.0 / (0.0032 * SR);
        f.run(r.noise(), 700.0 + 3600.0 * t * t, 1.3).bp * gate * ramp(t, 0.02) * (1.0 - ramp(t - 0.9, 0.1)) * 1.3
    });
    t.add(&seam, 0.0, 0.9, -0.15);
    t.add(&thump(0.9, 190.0, 40.0, 0.12, 0.7), 0.86, 0.5, 0.0);
    let (mut a, mut b, mut hum) = (Svf::default(), Svf::default(), Osc::default());
    let set = sound(1.4, |t| {
        let x = b.run(a.run(r.noise(), 500.0, 0.7).hp, 5200.0, 0.7).lp;
        (x * 0.22 + hum.saw(100.0) * 0.05) * ramp(t, 0.02) * (0.7 + 0.3 * (t * 43.0).sin()) * fall(t, 1.5)
    });
    t.add(&set, 0.88, 1.0, 0.1);
    t.fade(0.0, 0.3)
}

/// Hoo. Hoo, hoo. In a helmet that is much too large for it.
pub fn sob(v: u32) -> Take {
    let mut r = Rand::new(8700 + v);
    let top = r.range(560.0, 640.0);
    let (mut o, mut mouth) = (Osc::default(), Throat::default());
    let sobs = [(0.0, 0.26, 1.0), (0.36, 0.16, 0.7), (0.56, 0.34, 0.85)];
    let line = sound(1.05, |t| {
        let Some((at, long, loud)) = sobs.iter().copied().rev().find(|s| t >= s.0) else { return 0.0 };
        let u = (t - at) / long;
        if u > 1.0 {
            return 0.0;
        }
        // up into it, and it falls out of the end of its breath
        let f = top * (0.86 + 0.20 * (u * std::f32::consts::PI).sin() - 0.22 * u) * (1.0 + 0.03 * (t * 27.0).sin());
        mouth.say(o.saw(f) + 0.12 * r.noise(), &OO, &OH, u) * (u * std::f32::consts::PI).sin().powf(0.6) * loud
    });
    let mut t = Take::new(1.25);
    t.add(&line, 0.0, 0.8, 0.0);
    t.add(&line, 0.021, 0.3, 0.4);
    t.add(&line, 0.034, 0.22, -0.4);
    t
}
