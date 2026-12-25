# assets/sound

`astrobonk.bank` belongs here: every recording in the game, sealed into one file, which the build
puts inside the program. It is not in the repository on purpose; [`docs/SOUND.md`](../../docs/SOUND.md)
explains why, and how to make it again from the ledger and the ElevenLabs project it came from.

Without it the game builds and plays exactly the same, on the synthesised sounds in `src/sfx.rs`,
`src/band.rs` and `src/score.rs`.
