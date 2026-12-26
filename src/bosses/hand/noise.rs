//! What THE HAND sounds like: cloth and rubber, and the air it takes the place of. It has no voice. (Its steps
//! and its marbles are where they are, so `show` has those.)
//!
//! Five times it is made to open a finger, three times it waves; and each of those is a note of the tune the
//! whole world hums (`bosses::noise`): "My Bon-nie lies o-ver the o-". The last note of the line is his. It is
//! only heard if somebody waves back.

use super::farewell as last;
use super::*;
use crate::bosses::noise::{At, Note};
use crate::messages::Sfx;
use At::*;

/// Semitones over middle C, one to a finger, one to a wave, and the one that is owed.
pub const LINE: [f32; 9] = [7.0, 16.0, 14.0, 12.0, 14.0, 12.0, 9.0, 7.0, 4.0];

pub(in crate::bosses) fn score(f: &Fight, out: &mut Vec<Note>) {
    let whole = f.whole(TheHand);
    match (f.phase, f.step, f.does(TheHand)) {
        (0, Step::Enter, _) => {
            // something very large is on its way down, and the air has to go somewhere
            out.extend((0..9).map(|i| {
                let k = i as f32 / 8.0;
                (0.1 + 0.26 * i as f32, Sfx::Whoosh, -6.0 + 15.0 * k, -12.0 + 3.0 * k, It)
            }));
            // (as its shadow feels its way along; and where it stays, nothing)
            out.extend((0..3).map(|i| (0.30 + 0.42 * i as f32, Sfx::Creak, -5.0 + 2.0 * i as f32, -7.0 + 2.0 * i as f32, Aim)));
            out.extend([(STROKE, Sfx::Slam, 8.0, -6.0, It), (STROKE + 0.02, Sfx::Boom, 5.0, -9.0, It), (STROKE + 0.35, Sfx::Creak, 4.0, -4.0, It), (STROKE + 1.0, Sfx::Creak, 0.0, -1.0, It)]);
        }
        (0, Step::Warn, Does::Flick) => out.extend([(0.55, Sfx::Creak, 1.0, 1.0, It), (0.95, Sfx::Creak, 3.0, 3.0, It), (whole - 0.32, Sfx::Creak, 5.0, 6.0, It)]),
        (0, Step::Warn, Does::Drum) => out.extend([(0.0, Sfx::Whoosh, 4.0, -6.0, It), (0.55, Sfx::Creak, 0.0, 4.0, It)]),
        // off with it; and there are two of them
        (1, Step::Enter, _) => {
            out.extend([(0.05, Sfx::Whoosh, 8.0, -7.0, It), (0.22, Sfx::Whoosh, 9.0, -10.0, It)]);
            out.extend((0..4).map(|i| (PINCHES - 0.72 + 0.17 * i as f32, Sfx::Whoosh, 2.0 + 2.5 * i as f32, -12.0 + i as f32, It)));
            out.extend([(PINCHES, Sfx::Slam, 8.0, -5.0, It), (PINCHES + 0.02, Sfx::Boom, 4.0, -8.0, It), (PINCHES + 0.45, Sfx::Creak, 5.0, -5.0, It)]);
        }
        (1, Step::Warn, _) => out.extend((0..3).map(|i| (BEATS * i as f32 + 0.02, Sfx::Creak, 5.0 + 1.5 * i as f32, -4.0 + 3.0 * i as f32, It))),
        (1, Step::Strike, _) => {
            for late in if whole > CROSSES + 0.1 { &[0.0, AGAIN][..] } else { &[0.0][..] } {
                out.extend([(*late, Sfx::Slam, 6.0, -4.0, It), (late + 0.02, Sfx::Boom, 1.0, -6.0, It)]);
            }
            // (and the world goes round: glass on rubber)
            out.extend((0..5).map(|i| (0.5 + 0.55 * i as f32, Sfx::Squeak, -9.0, -12.0 + 1.5 * i as f32, It)));
        }
        // it shuts
        (2, Step::Enter, _) => {
            out.extend((0..5).map(|i| (0.55 + 0.13 * i as f32, Sfx::Whoosh, 5.0, -5.0 - 1.5 * i as f32, It)));
            out.extend([(SHUTS, Sfx::Slam, 9.0, -9.0, It), (SHUTS + 0.02, Sfx::Boom, 6.0, -11.0, It), (SHUTS + 0.5, Sfx::Creak, 4.0, -8.0, It)]);
        }
        (2, Step::Warn, _) => out.extend([(0.0, Sfx::Whoosh, 6.0, -8.0, It), (0.35, Sfx::Creak, 3.0, -3.0, Aim)]),
        (2, Step::Strike, _) => out.extend([(0.0, Sfx::Slam, 5.0, -3.0, It), (0.02, Sfx::Boom, -1.0, -5.0, It)]),
        // it goes on closing, all the time
        (2, Step::Rest, _) => out.push((0.9, Sfx::Creak, 1.0, -7.0, It)),
        (3, Step::Enter, _) => out.extend([(0.0, Sfx::Whoosh, 10.0, -4.0, It), (0.12, Sfx::Whoosh, 9.0, -9.0, It)]),
        (3, Step::Strike, _) => {
            let from = PHASES[3].enter;
            let mut at = |c: f32, sfx: Sfx, db: f32, pitch: f32| out.push((c - from, sfx, db, pitch, It));
            at(last::COMES.0 + 0.2, Sfx::Whoosh, 16.0, -11.0);
            for i in 0..3 {
                // (at the end of each of its swings, where a hand is for a moment)
                at(last::WAVES + last::WAVE * (i as f32 + 0.25), Sfx::Comb, 24.0, LINE[5 + i]);
                at(last::WAVES + last::WAVE * (i as f32 + 0.05), Sfx::Whoosh, 14.0, -7.0);
            }
            at(last::BACKS + 0.3, Sfx::Whoosh, 15.0, -10.0);
        }
        _ => {}
    }
}
