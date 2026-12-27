//! Tells `src/bank.rs` where the recordings are, if this checkout has them.
//!
//! They are one sealed file, `assets/sound/astrobonk.bank`, which is NOT in the repository
//! (docs/SOUND.md says why, and how to make it again). Without it the game still builds and runs:
//! it carries an empty bank and every sound falls back on its recipe.
//!
//! It hangs the badge on the Windows program (`src/ui/badge.rs` draws it).
//!
//! And it puts a number on the code itself, `ASTROBONK_CODE`: two builds play together only if they
//! have the same one (`net::PROTOCOL_ID`), because each of them lays the planet out for itself.

use std::path::{Path, PathBuf};

/// Every file of ours under `dir`. (Not what an editor, a merge or a Mac leaves beside them: two
/// people at the same commit have the same code.)
fn files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if path.is_dir() {
            files(&path, found);
        } else if !hidden && path.extension().is_some_and(|e| e == "rs" || e == "wgsl") {
            found.push(path);
        }
    }
}

/// A hash of the source (FNV-1a), the same on every system: whatever order a disk lists its files
/// in, whichever way its paths lean and however git ended the lines.
fn code(here: &Path) -> u64 {
    let mut found = vec![here.join("Cargo.lock")];
    files(&here.join("src"), &mut found);
    let mut named: Vec<(String, PathBuf)> =
        found.into_iter().map(|p| (p.strip_prefix(here).unwrap().to_string_lossy().replace('\\', "/"), p)).collect();
    named.sort();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for (name, path) in named {
        let text = std::fs::read(&path).unwrap_or_default();
        for b in name.bytes().chain([0]).chain(text.into_iter().filter(|b| *b != b'\r')).chain([0]) {
            hash = (hash ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// What Windows shows of the file before anybody opens it. No icon is no reason not to have a game.
fn badge(here: &Path) {
    println!("cargo:rerun-if-changed=assets/icon");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(&here.join("assets/icon/astrobonk.ico").to_string_lossy());
    for what in ["ProductName", "FileDescription"] {
        res.set(what, "ASTROBONK");
    }
    if let Err(e) = res.compile() {
        println!("cargo:warning=the program goes without its badge: {e}");
    }
}

fn main() {
    // the directory and not the file: cargo takes a watched file that is missing for a changed
    // one, and would build the game afresh every time in a checkout without the recordings
    println!("cargo:rerun-if-changed=assets/sound");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.lock");
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rustc-env=ASTROBONK_CODE={:016x}", code(&here));
    badge(&here);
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
