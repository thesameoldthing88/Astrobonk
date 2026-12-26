//! Colours, as a table (`docs/ACT_FOUR.md` §6). They are not for sale: a suit gets a star for the
//! bonks done in it, and each star brings a dye that every suit has in its own way. None of them
//! is red. Red is for danger, and for one strawberry.

use serde::{Deserialize, Serialize};

/// The names are the save's, so they stay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DyeKind {
    /// Its two colours changed round.
    InsideOut,
    /// Ink, with seams that glow.
    NightShift,
    MintCondition,
    /// White lines on blue.
    Blueprint,
    Golden,
}

/// Bonks in one suit for each of its stars.
pub const STARS: [u64; 5] = [500, 2_000, 6_000, 15_000, 40_000];
/// From this star on its own weapon starts at level 2...
pub const WEAPON_STAR: usize = 3;
/// ...and from this one its own talent is a quarter stronger.
pub const TALENT_STAR: usize = 5;

/// How many stars so many bonks are.
pub fn stars(bonks: u64) -> usize {
    STARS.iter().filter(|s| bonks >= **s).count()
}

impl DyeKind {
    /// In the order of the stars that bring them.
    pub const ALL: [DyeKind; 5] = [DyeKind::InsideOut, DyeKind::NightShift, DyeKind::MintCondition, DyeKind::Blueprint, DyeKind::Golden];

    pub fn name(self) -> &'static str {
        match self {
            DyeKind::InsideOut => "INSIDE OUT",
            DyeKind::NightShift => "NIGHT SHIFT",
            DyeKind::MintCondition => "MINT CONDITION",
            DyeKind::Blueprint => "BLUEPRINT",
            DyeKind::Golden => "GOLDEN",
        }
    }

    /// Which star brings it, from 1.
    pub fn star(self) -> usize {
        self.code() as usize
    }

    /// Its number on the wire. 0 is the suit as it was made. Never renumber, only append.
    pub fn code(self) -> u8 {
        match self {
            DyeKind::InsideOut => 1,
            DyeKind::NightShift => 2,
            DyeKind::MintCondition => 3,
            DyeKind::Blueprint => 4,
            DyeKind::Golden => 5,
        }
    }

    pub fn from_code(code: u8) -> Option<DyeKind> {
        Self::ALL.into_iter().find(|d| d.code() == code)
    }
}

pub fn self_check() -> Result<(), String> {
    for (i, d) in DyeKind::ALL.into_iter().enumerate() {
        if d.star() != i + 1 || DyeKind::from_code(d.code()) != Some(d) || d.name().chars().any(|c| c.is_ascii_lowercase()) {
            return Err(format!("dyes: {} is not what star {} brings", d.name(), i + 1));
        }
    }
    let counted = [0, 499, 500, 1_999, 2_000, 39_999, 40_000, u64::MAX].map(stars);
    if counted != [0, 0, 1, 1, 2, 4, 5, 5] || DyeKind::from_code(0).is_some() || STARS.len() != DyeKind::ALL.len() || !(1..TALENT_STAR).contains(&WEAPON_STAR) || TALENT_STAR > STARS.len() {
        return Err(format!("dyes: the stars are miscounted: {counted:?}"));
    }
    Ok(())
}
