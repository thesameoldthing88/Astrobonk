//! IGNITION. The first second of the program, and the one thing that can go wrong in it that
//! nobody would ever hear about: the graphics do not start, and the game is gone without having
//! been there.
//!
//! So the log and whoever reads from it (`playlog::open`, `home::apologise`) stand ready before
//! anything asks for a graphics card. And on Windows there are two ways into a card, Vulkan and
//! DirectX 12, and either of them may be old, missing or broken: what falls over before the first
//! picture is started again by the next way, quietly.
//!
//! A note beside the save (`graphics.txt`) says which way was being tried, and then whether it
//! worked. That finds a driver again that worked once, and it also catches the one that takes the
//! whole program with it, where there is nobody left to start it again: the note still says
//! "trying", and the next start goes by the next way.

use bevy::app::{TaskPoolOptions, TaskPoolPlugin, TaskPoolThreadAssignmentPolicy};
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Whatever the library thinks best, and then by name.
const WAYS: [&str; 3] = if cfg!(windows) { [BEST, "vulkan", "dx12"] } else { [BEST, "vulkan", "gl"] };
const BEST: &str = "best";

/// The library's own switch.
const SWITCH: &str = "WGPU_BACKEND";
/// How the next try is told how many there have been, and where the story is being written.
const TRIES: &str = "ASTROBONK_TRIES";
const STORY: &str = "ASTROBONK_STORY";

/// There has been a picture. From here on whatever falls over has another reason.
static LIT: AtomicBool = AtomicBool::new(false);

pub fn is_lit() -> bool {
    LIT.load(Relaxed)
}

fn note() -> PathBuf {
    crate::home::folder().join("graphics.txt")
}

fn write_down(way: &str, how: &str) {
    let _ = std::fs::write(note(), format!("{way} {how}\n(The way into the graphics card that works here. Delete this file, and the game finds out again.)\n"));
}

/// The way to go, by what the note says. `trying` is somebody who never came back.
fn by_the_note(note: &str) -> &'static str {
    let mut words = note.split_whitespace();
    let i = words.next().and_then(|w| WAYS.iter().position(|x| *x == w)).unwrap_or(0);
    match words.next() {
        Some("works") => WAYS[i],
        Some("trying") => WAYS[(i + 1) % WAYS.len()],
        _ => BEST,
    }
}

fn way() -> &'static str {
    let set = std::env::var(SWITCH).unwrap_or_default();
    WAYS.into_iter().find(|w| *w == set).unwrap_or(BEST)
}

/// Before anything asks for a card. (Whoever has said by which way, from outside, is obeyed.)
pub fn choose() {
    if crate::dev_mode() {
        return;
    }
    if std::env::var_os(SWITCH).is_none() {
        let way = by_the_note(&std::fs::read_to_string(note()).unwrap_or_default());
        if way != BEST {
            std::env::set_var(SWITCH, way);
        }
    }
    write_down(way(), "trying");
    crate::playlog::line(format!("graphics: {}", way()));
}

/// Where the story of this start is being written, if this is not its first try.
pub fn story() -> Option<PathBuf> {
    std::env::var_os(STORY).map(PathBuf::from)
}

/// It fell over before anybody saw anything: once more, by the next way. False when this was
/// not that, or there is no other way left.
pub fn another_way(log: &Path) -> bool {
    static ASKED: AtomicBool = AtomicBool::new(false);
    if is_lit() || crate::dev_mode() || ASKED.swap(true, Relaxed) {
        return false;
    }
    let tries: usize = std::env::var(TRIES).ok().and_then(|n| n.parse().ok()).unwrap_or(0) + 1;
    let i = WAYS.iter().position(|w| *w == way()).unwrap_or(0);
    let next = WAYS[(i + 1) % WAYS.len()];
    if tries >= WAYS.len() {
        // (none of them. Tomorrow there may be a new driver: from the beginning, then)
        let _ = std::fs::remove_file(note());
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    crate::playlog::line(format!("no picture by way of {}: starting again by way of {next}\n", way()));
    let mut again = std::process::Command::new(exe);
    again.args(std::env::args_os().skip(1)).env(TRIES, tries.to_string()).env(STORY, log);
    if next == BEST { again.env_remove(SWITCH) } else { again.env(SWITCH, next) };
    again.spawn().is_ok()
}

/// He closed it before it had opened, or it is over: that was nobody's driver.
pub fn goodbye() {
    if !crate::dev_mode() && !is_lit() {
        let _ = std::fs::remove_file(note());
    }
}

/// Who works on what. The engine gives a quarter of the machine to its painters (the threads that
/// build pipelines), which on a small laptop is one man with a hundred pots to mix before the
/// curtain can go up. Nobody else has anything to do in the dark, so there are nearly as many of
/// them here as there are cores; once the paint is mixed they sit down and cost nothing. The
/// others are as many as the engine would have taken.
pub fn hands() -> TaskPoolPlugin {
    let cores = bevy::tasks::available_parallelism();
    let quarter = ((cores as f32 * 0.25).round() as usize).clamp(1, 4);
    let (reading, painting, playing) = (quarter, cores.saturating_sub(1).clamp(1, 8), cores.saturating_sub(2 * quarter).max(1));
    let just = |n| TaskPoolThreadAssignmentPolicy { min_threads: n, max_threads: n, percent: 0.0, on_thread_spawn: None, on_thread_destroy: None };
    let all = reading + painting + playing;
    TaskPoolPlugin { task_pool_options: TaskPoolOptions { min_total_threads: all, max_total_threads: all, io: just(reading), async_compute: just(painting), compute: just(playing) } }
}

pub struct IgnitionPlugin;

impl Plugin for IgnitionPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, what_draws).add_systems(Update, the_first_picture.run_if(|| !is_lit()));
    }
}

/// The first question about any trouble with the picture.
fn what_draws(card: Option<Res<RenderAdapterInfo>>) {
    if let Some(c) = card {
        crate::playlog::line(format!("drawn by: {} ({:?}, {:?}, driver {} {})", c.name, c.device_type, c.backend, c.driver, c.driver_info));
    }
}

/// The computer paints all of this without a graphics card, and somebody should tell him.
pub fn by_hand(card: Option<&RenderAdapterInfo>) -> bool {
    !crate::dev_mode() && card.is_some_and(|c| format!("{:?}", c.device_type) == "Cpu")
}

/// By way of DirectX 12 it is Microsoft's old compiler that mixes the paint (a new one would have
/// to lie beside the game). It mixes all of ours, and it takes its time: 14 to 27 seconds over the
/// crowd's alone, on a busy machine, where the others take a blink. Whoever waits has to know.
pub fn mixes_slowly(card: Option<&RenderAdapterInfo>) -> bool {
    card.is_some_and(|c| format!("{:?}", c.backend) == "Dx12")
}

/// The curtain has gone up once: every pipeline of the title was built, and there was a picture.
fn the_first_picture(curtain: Res<crate::curtain::Curtain>, time: Res<Time<Real>>) {
    if !curtain.is_gone() {
        return;
    }
    LIT.store(true, Relaxed);
    crate::playlog::line(format!("first picture: after {:.1} s, by way of {}", time.elapsed_secs(), way()));
    if crate::dev_mode() {
        return;
    }
    if way() == BEST {
        let _ = std::fs::remove_file(note());
    } else {
        write_down(way(), "works");
    }
}

pub fn self_check() -> Result<(), String> {
    let (one, two) = (WAYS[1], WAYS[2]);
    let want = [
        (String::new(), BEST),
        ("nonsense from another program".into(), BEST),
        (format!("{one} works\n(words)"), one),
        (format!("{two} works"), two),
        (format!("{BEST} trying\n(words)"), one),
        (format!("{one} trying"), two),
        (format!("{two} trying"), BEST),
        (one.into(), BEST),
    ];
    for (note, there) in want {
        if by_the_note(&note) != there {
            return Err(format!("a note that says {note:?} sends him by way of {}", by_the_note(&note)));
        }
    }
    Ok(())
}
