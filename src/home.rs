//! Where a machine keeps what is Milo's, and the manners of a game somebody double-clicked.
//!
//! One folder for the save and the session logs, where each system wants such things to be. No
//! black console beside the game (`windows_subsystem` in `main.rs`), and so something has to say
//! so when it falls over: the last thing a player sees must not be a window that was there.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// `%APPDATA%\astrobonk`, `~/Library/Application Support/astrobonk` on a Mac, and
/// `~/.local/share/astrobonk` everywhere else.
pub fn folder() -> PathBuf {
    base(|k| std::env::var_os(k), cfg!(target_os = "macos")).join(crate::config::SAVE_DIR)
}

/// (`APPDATA` goes first on every system: the test harness points it at a folder it throws away.)
fn base(var: impl Fn(&str) -> Option<OsString>, mac: bool) -> PathBuf {
    let var = |k: &str| var(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("APPDATA")
        .or_else(|| if mac { var("HOME").map(|h| h.join("Library/Application Support")) } else { var("XDG_DATA_HOME") })
        .or_else(|| var("HOME").map(|h| h.join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Of the files in there that are called `name…`, whose names tell their age, only the newest
/// `keep` stay.
pub fn keep_newest(dir: &Path, name: &str, keep: usize) {
    let Ok(files) = std::fs::read_dir(dir) else { return };
    let mut old: Vec<PathBuf> = files
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(name)))
        .collect();
    old.sort();
    for p in old.iter().rev().skip(keep) {
        let _ = std::fs::remove_file(p);
    }
}

/// The player's build has nowhere to print. Started from a console, with a flag that is there to
/// be read, it borrows that one. (Sent into a file, or built for us, it has somewhere already.)
pub fn borrow_a_console() {
    #[cfg(windows)]
    if std::env::args().len() > 1 {
        const OUT: u32 = -11i32 as u32;
        const PARENT: u32 = u32::MAX;
        // SAFETY: two plain calls into kernel32 that take numbers.
        unsafe {
            let out = win::GetStdHandle(OUT);
            if out.is_null() || out as isize == -1 {
                win::AttachConsole(PARENT);
            }
        }
    }
}

/// What a big picture or a mesh was unpacked in goes back to the system as soon as it is done with. glibc keeps a heap for
/// every thread, and what a big thing leaves behind in one of them stays there: two hundred megabytes, in a window that has
/// only just opened. (Windows needs no telling.)
pub fn give_memory_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn mallopt(what: i32, value: i32) -> i32;
        }
        const MMAP_THRESHOLD: i32 = -3;
        const ARENA_MAX: i32 = -8;
        // SAFETY: two numbers for the allocator, before there is a second thread.
        unsafe {
            mallopt(MMAP_THRESHOLD, 1 << 20);
            mallopt(ARENA_MAX, 4);
        }
    }
}

/// Tell somebody who has just lost the game what became of it. Once: what falls over takes other
/// things with it.
pub fn apologise(why: &str, log: &Path) {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if SAID.swap(true, std::sync::atomic::Ordering::Relaxed) || crate::dev_mode() {
        return;
    }
    let text = sorry(why, log, crate::ignition::is_lit());
    #[cfg(windows)]
    {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        const ICON_ERROR_ON_TOP: u32 = 0x10 | 0x4_0000;
        // SAFETY: both texts end in a zero and outlive the call, and there is no owner window.
        unsafe {
            win::MessageBoxW(std::ptr::null_mut(), wide(&text).as_ptr(), wide("ASTROBONK").as_ptr(), ICON_ERROR_ON_TOP);
        }
    }
    #[cfg(not(windows))]
    eprintln!("{text}");
}

/// (`lit`: there had been a picture. Before that it is nearly always the same thing, and he can
/// do something about it.)
fn sorry(why: &str, log: &Path, lit: bool) -> String {
    let why: String = why.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
    let what = if lit {
        "ASTROBONK has stopped, and that is not your fault."
    } else {
        "ASTROBONK could not switch on the picture.\n\nThis is nearly always the graphics driver. Please update it (Windows Update, or the page of NVIDIA, AMD or Intel), start the computer again and give it another try."
    };
    format!("{what}\n\nWhat happened:\n{why}\n\nThe whole story is in this file. Please send it to whoever gave you the game:\n{}", log.display())
}

/// Gone, at once: somebody else has been started in our place. (Not `exit`, which asks every
/// library to tidy up first, and one of them is the driver that has just fallen over.)
pub fn leave() -> ! {
    // SAFETY: two plain calls into kernel32; the handle is the one that means "this program".
    #[cfg(windows)]
    unsafe {
        win::TerminateProcess(win::GetCurrentProcess(), 0);
    }
    std::process::exit(0)
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetStdHandle(which: u32) -> *mut c_void;
        pub fn AttachConsole(process: u32) -> i32;
        pub fn GetCurrentProcess() -> *mut c_void;
        pub fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
}

pub fn self_check() -> Result<(), String> {
    let at = |vars: &'static [(&str, &str)], mac| base(|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v)), mac);
    let want: [(&'static [(&str, &str)], bool, &str); 6] = [
        (&[("APPDATA", "/a"), ("HOME", "/h")], false, "/a"),
        (&[("APPDATA", ""), ("HOME", "/h")], false, "/h/.local/share"),
        (&[("XDG_DATA_HOME", "/x"), ("HOME", "/h")], false, "/x"),
        (&[("XDG_DATA_HOME", "/x"), ("HOME", "/h")], true, "/h/Library/Application Support"),
        (&[], false, "."),
        (&[], true, "."),
    ];
    for (vars, mac, there) in want {
        if at(vars, mac) != Path::new(there) {
            return Err(format!("with {vars:?} (mac: {mac}) his things are kept in {:?}", at(vars, mac)));
        }
    }
    let dir = std::env::temp_dir().join(format!("astrobonk-home-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for i in 10..40 {
        let _ = std::fs::write(dir.join(format!("session-{i}.log")), "x");
    }
    let _ = std::fs::write(dir.join("save.json"), "x");
    keep_newest(&dir, "session-", 20);
    let left = |n: &str| dir.join(n).exists();
    let right = !left("session-19.log") && left("session-20.log") && left("session-39.log") && left("save.json");
    let _ = std::fs::remove_dir_all(&dir);
    if !right {
        return Err("the wrong logs were thrown away".into());
    }
    for lit in [true, false] {
        let words = sorry("called `Option::unwrap()`\n  on a `None` value", Path::new("/logs/session-1.log"), lit);
        if !words.contains("called `Option::unwrap()` on a `None` value") || !words.contains("/logs/session-1.log") || lit == words.contains("driver") {
            return Err(format!("the apology leaves out what matters: {words}"));
        }
    }
    Ok(())
}
