//! Tells `src/bank.rs` where the recordings are, if this checkout has them.
//!
//! They are one sealed file, `assets/sound/astrobonk.bank`, which is NOT in the repository
//! (docs/SOUND.md says why, and how to make it again). Without it the game still builds and runs:
//! it carries an empty bank and every sound falls back on its recipe.

use std::path::{Path, PathBuf};

fn main() {
    // the directory and not the file: cargo takes a watched file that is missing for a changed
    // one, and would build the game afresh every time in a checkout without the recordings
    println!("cargo:rerun-if-changed=assets/sound");
    println!("cargo:rerun-if-changed=build.rs");
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let bank = here.join("assets/sound/astrobonk.bank");
    let bank = if bank.is_file() {
        bank
    } else {
        let empty = Path::new(&std::env::var("OUT_DIR").unwrap()).join("empty.bank");
        std::fs::write(&empty, b"").unwrap();
        empty
    };
    println!("cargo:rustc-env=ASTROBONK_BANK={}", bank.display());
}
