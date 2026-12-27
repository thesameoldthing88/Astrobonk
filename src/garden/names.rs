//! WHO MADE IT: the one table of names. The way back (`credits`) shows a card a world, in this order,
//! and whoever wants to be in it is written here and nowhere else.
//!
//! **The first card is the director's.** Its line is empty on purpose: write the name between the two
//! quotation marks. As long as nobody has, a line is drawn there for him to sign on.

/// (what for, who). A card can have several of them; an empty name is a line to sign on.
pub type Card = &'static [(&'static str, &'static str)];

pub const DIRECTOR: Card = &[("a game by", "")];

/// One for every world on the way back, the last one first.
pub const CARDS: [Card; 5] = [
    // the Dark Moon
    &[("the astronaut", "HIMSELF"), ("the turtle", "HIM"), ("Mission Control", "HERSELF")],
    // Brrrr-9
    &[("every picture in it", "ARITHMETIC"), ("the big ones", "DID THEIR OWN STUNTS")],
    // Pebble
    &[("the voices and the band", "ELEVENLABS"), ("the engine room", "BEVY, IN RUST")],
    // Mars
    &[("the tune", "NOBODY KNOWS"), ("(it lies over the ocean)", "MY BONNIE")],
    // the Moon
    &[("no turtle was hurried", "IN THE MAKING OF THIS GAME")],
];

/// And when he is back at the wreck.
pub const LAST: Card = &[("thank you", "FOR WALKING HIM HOME")];

pub fn self_check() -> Result<(), String> {
    let all = std::iter::once(&DIRECTOR).chain(&CARDS).chain(std::iter::once(&LAST));
    for (what, who) in all.flat_map(|c| c.iter()) {
        if what.is_empty() || what.len() > 40 || who.len() > 30 {
            return Err(format!("the credits have no room for \"{what} {who}\""));
        }
    }
    if DIRECTOR.len() != 1 {
        return Err("the first card of the credits is the director's, and nobody else is on it".into());
    }
    Ok(())
}
