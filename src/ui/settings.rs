//! Settings overlay — a tabbed panel reachable from the main menu and the pause menu (GDD §13:
//! every setting is reachable mid-run, so nobody has to quit a run to fix the thing hurting
//! their eyes). Adjusts persisted MetaSave fields live and saves on every change. Works in any
//! AppState since it's an overlay, not a screen. This is the table of what there is to set, and
//! the keys and clicks that set it; what it looks like is `console.rs`.
//!
//! Tabs: GENERAL (master, music, effects and voices; how much the screen and the pad shake) ·
//! DISPLAY (full screen, how sharp the 3D picture is, how many of them a second, how big the
//! interface, captions, damage numbers) · HANDS (which key does what: that page is `hands.rs`) ·
//! FEEL (mouse and sticks, hold or press once) · VISION (colorblind palettes, high-contrast
//! telegraphs, flash reduction, photosensitivity) · ASSIST (difficulty as options). What a name does
//! not say by itself is said under it ([`Setting::says`]), or, where there is no room, at the foot of
//! the panel while he is on it ([`Setting::tells`]), in words for somebody who has never opened a
//! settings page.

use super::console;
use super::finger::Finger;
use super::kit::Kit;
use super::scraps::Scraps;
use super::MenuFit;
use crate::audio::Desk;
use crate::config::*;
use crate::content::palettes::Palette;
use crate::input::{Act, Acts, Way};
use crate::messages::Sfx;
use crate::mixer::{Cmd, Cue};
use crate::pace::Pace;
use crate::save::{MetaSave, NumberMode};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

#[derive(Resource, Default)]
pub struct SettingsOpen(pub bool);

#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    #[default]
    General,
    Display,
    Hands,
    Feel,
    Vision,
    Assist,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 6] = [SettingsTab::General, SettingsTab::Display, SettingsTab::Hands, SettingsTab::Feel, SettingsTab::Vision, SettingsTab::Assist];

    pub fn label(&self) -> &'static str {
        match self {
            SettingsTab::General => "GENERAL",
            SettingsTab::Display => "DISPLAY",
            SettingsTab::Hands => "HANDS",
            SettingsTab::Feel => "FEEL",
            SettingsTab::Vision => "VISION",
            SettingsTab::Assist => "ASSIST",
        }
    }

    pub fn blurb(&self) -> &'static str {
        match self {
            SettingsTab::General => "How loud everything is, and how much of it shakes: the screen, and the\npad in your hands.",
            SettingsTab::Display => "On AUTO the 3D picture only goes soft when this computer cannot keep up.\nFewer pictures a second keep a small machine cool and quiet.",
            SettingsTab::Hands => "Pick a line, then press what you want for it, on whatever you like.\nIf that was taken, the two of them change places.",
            SettingsTab::Feel => "How far a push goes, and what your hands have to do.",
            SettingsTab::Vision => "Every warning has a shape and a move of its own, whatever its color:\nrings that pulse, dashes that march, ground that cracks.",
            SettingsTab::Assist => "Make it gentler. The silver is the same. The receipt says you had help,\nand your best daily with help is kept on a line of its own.",
        }
    }

    pub fn settings(&self) -> &'static [Setting] {
        match self {
            SettingsTab::General => &[Setting::Master, Setting::Music, Setting::Sfx, Setting::Voices, Setting::Shake, Setting::Rumble],
            SettingsTab::Display => &[Setting::Fullscreen, Setting::Picture, Setting::Pace, Setting::UiScale, Setting::Captions, Setting::Numbers, Setting::NumberSize],
            SettingsTab::Hands => &[],
            SettingsTab::Feel => &[Setting::Sensitivity, Setting::StickSpeed, Setting::Flip, Setting::DeadZone, Setting::Southpaw, Setting::JumpOnce, Setting::SlideOnce, Setting::Lean],
            SettingsTab::Vision => &[Setting::Palette, Setting::HighContrast, Setting::FlashReduction, Setting::Photosensitive],
            SettingsTab::Assist => &[Setting::Density, Setting::EnemyDamage, Setting::ReviveToken],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    Master,
    Music,
    Sfx,
    Voices,
    Shake,
    Rumble,
    Sensitivity,
    StickSpeed,
    Flip,
    DeadZone,
    Southpaw,
    JumpOnce,
    SlideOnce,
    Lean,
    Fullscreen,
    Picture,
    Pace,
    UiScale,
    Captions,
    Numbers,
    NumberSize,
    Palette,
    HighContrast,
    FlashReduction,
    Photosensitive,
    Density,
    EnemyDamage,
    ReviveToken,
}

/// How a row steps: a bounded slider, an on/off toggle, or a cycle through named choices.
/// Every kind is read and written as an f32 (toggles 0/1, choices an index) so one pair of
/// keys drives them all.
pub enum Kind {
    Slider { min: f32, max: f32, step: f32 },
    Toggle,
    Choice(usize),
}

/// Which of the two is upside down (the mouse is 1, the stick 2).
const FLIPS: [&str; 4] = ["NEITHER", "THE MOUSE", "THE STICK", "BOTH"];

impl Setting {
    pub fn label(&self) -> &'static str {
        match self {
            Setting::Master => "MASTER VOLUME",
            Setting::Music => "MUSIC",
            Setting::Sfx => "SOUND FX",
            Setting::Voices => "VOICES",
            Setting::Shake => "SCREEN SHAKE",
            Setting::Rumble => "RUMBLE",
            Setting::Sensitivity => "MOUSE SPEED",
            Setting::StickSpeed => "STICK SPEED",
            Setting::Flip => "UPSIDE DOWN",
            Setting::DeadZone => "DEAD ZONE",
            Setting::Southpaw => "WALK WITH THE",
            Setting::JumpOnce => "JUMP",
            Setting::SlideOnce => "SLIDE",
            Setting::Lean => "A LITTLE HELP",
            Setting::Fullscreen => "FULL SCREEN",
            Setting::Picture => "3D RESOLUTION",
            Setting::Pace => "PICTURES A SECOND",
            Setting::UiScale => "SIZE OF THE WRITING",
            Setting::Captions => "CAPTIONS",
            Setting::Numbers => "DAMAGE NUMBERS",
            Setting::NumberSize => "NUMBER SIZE",
            Setting::Palette => "COLOR PALETTE",
            Setting::HighContrast => "DANGER OUTLINES",
            Setting::FlashReduction => "SOFTER FLASHES",
            Setting::Photosensitive => "NO FLICKER",
            Setting::Density => "ENEMY DENSITY",
            Setting::EnemyDamage => "ENEMY DAMAGE",
            Setting::ReviveToken => "ONE MORE CHANCE",
        }
    }
    /// Under the name, where the name is not enough.
    pub fn says(&self) -> &'static str {
        match self {
            Setting::Palette => "if some colors look alike to you",
            Setting::HighContrast => "a white edge round every warning",
            Setting::FlashReduction => "the same flashes, about half as bright",
            Setting::Photosensitive => "photosensitive? this one. nothing blinks fast",
            Setting::Density => "how many of them come",
            Setting::EnemyDamage => "what a bite costs",
            Setting::ReviveToken => "go down once, and get up again",
            Setting::Rumble => "how hard a pad shakes",
            _ => "",
        }
    }
    /// At the foot of the panel, while he is on it.
    pub fn tells(&self) -> &'static str {
        match self {
            Setting::Sensitivity => "How far a push of the mouse turns you.",
            Setting::StickSpeed => "How fast a stick turns you round.",
            Setting::Flip => "Pull back to look up, the way pilots do.",
            Setting::DeadZone => "For a stick that wanders off by itself: as far as this it may.",
            Setting::Southpaw => "The other stick looks round.",
            Setting::JumpOnce => "PRESS ONCE holds it for you until you land.",
            Setting::SlideOnce => "PRESS ONCE slides until it runs out, or you press again.",
            Setting::Lean => "Turns a stick's view gently toward trouble. A mouse gets none.",
            _ => "",
        }
    }
    pub fn kind(&self) -> Kind {
        match self {
            Setting::Master | Setting::Music | Setting::Sfx | Setting::Voices | Setting::Rumble | Setting::Lean => Kind::Slider { min: 0.0, max: 1.0, step: 0.1 },
            Setting::Sensitivity => Kind::Slider { min: 0.25, max: 3.0, step: 0.15 },
            Setting::StickSpeed => Kind::Slider { min: STICK_SPEED_MIN, max: STICK_SPEED_MAX, step: 0.1 },
            Setting::DeadZone => Kind::Slider { min: STICK_DEAD_MIN, max: STICK_DEAD_MAX, step: 0.03 },
            Setting::Flip => Kind::Choice(FLIPS.len()),
            Setting::Southpaw | Setting::JumpOnce | Setting::SlideOnce => Kind::Choice(2),
            Setting::Pace => Kind::Choice(Pace::ALL.len()),
            // §13: 0–100%, where 100% is the canon budget that respects the 1.8° clamp
            Setting::Shake => Kind::Slider { min: 0.0, max: 1.0, step: 0.1 },
            Setting::UiScale => Kind::Slider { min: UI_SCALE_MIN, max: UI_SCALE_MAX, step: 0.05 },
            Setting::NumberSize => Kind::Slider { min: NUMBER_SIZE_MIN, max: NUMBER_SIZE_MAX, step: 0.1 },
            Setting::Density => Kind::Slider { min: ASSIST_DENSITY_MIN, max: 1.0, step: 0.05 },
            Setting::EnemyDamage => Kind::Slider { min: ASSIST_DAMAGE_MIN, max: 1.0, step: 0.05 },
            Setting::Numbers => Kind::Choice(NumberMode::ALL.len()),
            Setting::Palette => Kind::Choice(Palette::ALL.len()),
            Setting::Picture => Kind::Choice(crate::picture::CHOICES),
            Setting::Fullscreen | Setting::Captions | Setting::HighContrast | Setting::FlashReduction | Setting::Photosensitive | Setting::ReviveToken => Kind::Toggle,
        }
    }
    pub fn get(&self, s: &MetaSave) -> f32 {
        let flag = |b: bool| if b { 1.0 } else { 0.0 };
        let a = &s.accessibility;
        match self {
            Setting::Master => s.volume,
            Setting::Music => s.music_volume,
            Setting::Sfx => s.sfx_volume,
            Setting::Voices => s.voice_volume,
            Setting::Shake => s.shake_scale,
            Setting::Rumble => s.hands.rumble(s.shake_scale),
            Setting::Sensitivity => s.sensitivity,
            Setting::StickSpeed => s.hands.stick_speed,
            Setting::Flip => flag(s.hands.mouse_flip) + 2.0 * flag(s.hands.stick_flip),
            Setting::DeadZone => s.hands.dead_zone,
            Setting::Southpaw => flag(s.hands.southpaw),
            Setting::JumpOnce => flag(s.hands.jump_once),
            Setting::SlideOnce => flag(s.hands.slide_once),
            Setting::Lean => s.hands.lean,
            Setting::Fullscreen => flag(s.fullscreen),
            Setting::Picture => crate::picture::chosen(s) as f32,
            Setting::Pace => Pace::ALL.iter().position(|p| *p == s.pace).unwrap_or(0) as f32,
            Setting::UiScale => a.ui_scale,
            Setting::Captions => flag(a.captions),
            Setting::Numbers => NumberMode::ALL.iter().position(|m| *m == a.numbers).unwrap_or(0) as f32,
            Setting::NumberSize => a.number_size,
            Setting::Palette => Palette::ALL.iter().position(|p| *p == a.palette).unwrap_or(0) as f32,
            Setting::HighContrast => flag(a.high_contrast),
            Setting::FlashReduction => flag(a.flash_reduction),
            Setting::Photosensitive => flag(a.photosensitive),
            Setting::Density => s.assist.enemy_density,
            Setting::EnemyDamage => s.assist.enemy_damage,
            Setting::ReviveToken => flag(s.assist.revive_token),
        }
    }
    fn set(&self, s: &mut MetaSave, v: f32) {
        let on = v > 0.5;
        let idx = v.round().max(0.0) as usize;
        let a = &mut s.accessibility;
        match self {
            Setting::Master => s.volume = v,
            Setting::Music => s.music_volume = v,
            Setting::Sfx => s.sfx_volume = v,
            Setting::Voices => s.voice_volume = v,
            Setting::Shake => s.shake_scale = v,
            Setting::Rumble => s.hands.rumble = Some(v),
            Setting::Sensitivity => s.sensitivity = v,
            Setting::StickSpeed => s.hands.stick_speed = v,
            Setting::Flip => (s.hands.mouse_flip, s.hands.stick_flip) = (idx & 1 != 0, idx & 2 != 0),
            Setting::DeadZone => s.hands.dead_zone = v,
            Setting::Southpaw => s.hands.southpaw = on,
            Setting::JumpOnce => s.hands.jump_once = on,
            Setting::SlideOnce => s.hands.slide_once = on,
            Setting::Lean => s.hands.lean = v,
            Setting::Fullscreen => s.fullscreen = on,
            Setting::Picture => crate::picture::choose(s, idx),
            Setting::Pace => s.pace = Pace::ALL[idx % Pace::ALL.len()],
            Setting::UiScale => a.ui_scale = v,
            Setting::Captions => a.captions = on,
            Setting::Numbers => a.numbers = NumberMode::ALL[idx % NumberMode::ALL.len()],
            Setting::NumberSize => a.number_size = v,
            Setting::Palette => a.palette = Palette::ALL[idx % Palette::ALL.len()],
            Setting::HighContrast => a.high_contrast = on,
            Setting::FlashReduction => a.flash_reduction = on,
            Setting::Photosensitive => a.photosensitive = on,
            Setting::Density => s.assist.enemy_density = v,
            Setting::EnemyDamage => s.assist.enemy_damage = v,
            Setting::ReviveToken => s.assist.revive_token = on,
        }
    }
    /// One press of `-` (dir -1) or `+` (dir +1). Sliders clamp at their ends; toggles flip;
    /// choices wrap around.
    fn step(&self, s: &mut MetaSave, dir: f32) {
        let v = self.get(s);
        let next = match self.kind() {
            // snapped to the step grid so repeated presses never drift (0.1 + 0.1 + ...)
            Kind::Slider { min, max, step } => (((v + dir * step) / step).round() * step).clamp(min, max),
            Kind::Toggle => 1.0 - v,
            Kind::Choice(n) => (v.round() as i32 + dir as i32).rem_euclid(n as i32) as f32,
        };
        self.set(s, next);
    }
    pub fn display(&self, v: f32) -> String {
        match self {
            Setting::Sensitivity => format!("{v:.2}x"),
            Setting::NumberSize | Setting::StickSpeed => format!("{v:.1}x"),
            Setting::Flip => FLIPS[v.round() as usize % FLIPS.len()].to_string(),
            Setting::Southpaw => if v > 0.5 { "RIGHT STICK" } else { "LEFT STICK" }.to_string(),
            Setting::JumpOnce | Setting::SlideOnce => if v > 0.5 { "PRESS ONCE" } else { "HOLD" }.to_string(),
            Setting::Pace => Pace::ALL[v.round() as usize % Pace::ALL.len()].name().to_string(),
            Setting::Numbers => NumberMode::ALL[v.round() as usize % NumberMode::ALL.len()].name().to_string(),
            Setting::Palette => Palette::ALL[v.round() as usize % Palette::ALL.len()].name().to_string(),
            Setting::Picture => crate::picture::name(v.round() as usize),
            _ => match self.kind() {
                Kind::Toggle => if v > 0.5 { "ON" } else { "OFF" }.to_string(),
                _ => format!("{:.0}%", v * 100.0),
            },
        }
    }
}

#[derive(Component)]
pub struct SettingsRoot;
/// One press of `-`, `+`, an arrow or a switch.
#[derive(Component)]
pub struct SettingsStep {
    pub setting: Setting,
    pub dir: f32,
}
#[derive(Component)]
pub struct SettingsTabBtn(pub SettingsTab);
#[derive(Component)]
pub struct SettingsClose;

/// Where a hand is: the fader that is being held.
#[derive(Resource, Default)]
pub struct Hands {
    /// With where it is held. The size of the interface is not set until it is let go of: it
    /// would move the fader out from under the hand.
    held: Option<(Setting, f32)>,
}

impl Hands {
    /// What the panel shows a setting at.
    pub fn reads(&self, s: Setting, save: &MetaSave) -> f32 {
        match self.held {
            Some((h, v)) if h == s => v,
            _ => s.get(save),
        }
    }
}

/// Open and close the overlay after `SettingsOpen`, and turn its pages.
#[allow(clippy::too_many_arguments)]
pub fn settings_panel(
    mut commands: Commands,
    mut acts: ResMut<Acts>,
    mut open: ResMut<SettingsOpen>,
    mut tab: ResMut<SettingsTab>,
    mut hands: ResMut<Hands>,
    save: Res<MetaSave>,
    (kit, scraps): (Res<Kit>, Res<Scraps>),
    q_root: Query<Entity, With<SettingsRoot>>,
    page: Query<Entity, With<console::Page>>,
    tabs: Query<(&Interaction, &SettingsTabBtn), Changed<Interaction>>,
    closes: Query<&Interaction, (Changed<Interaction>, With<SettingsClose>)>,
) {
    // (used up: the same key takes down whatever they were opened over, and one is enough. DONE is
    // the big button here, and the one that pauses on a pad is that on every page)
    if open.0 && !q_root.is_empty() && (acts.take(Act::Back) || acts.start() || closes.iter().any(|i| *i == Interaction::Pressed)) {
        acts.spend(Act::Pause);
        open.0 = false;
    }
    if !open.0 {
        // (whoever closed them: a key, DONE, or a run that has begun, `main::settings_need_a_table`)
        for e in &q_root {
            commands.entity(e).despawn();
            save.save();
        }
        return;
    }
    if q_root.is_empty() {
        *hands = Hands::default();
        console::open(&mut commands, &kit, &scraps, *tab, &save);
        return;
    }
    let mut to = tabs.iter().find(|(i, _)| **i == Interaction::Pressed).map(|(_, t)| t.0);
    let turn = acts.just(Act::TabRight) as usize + acts.just(Act::TabLeft) as usize * (SettingsTab::ALL.len() - 1);
    if turn > 0 {
        let i = SettingsTab::ALL.iter().position(|t| *t == *tab).unwrap_or(0);
        to = Some(SettingsTab::ALL[(i + turn) % SettingsTab::ALL.len()]);
    }
    if let Some(to) = to.filter(|t| *t != *tab) {
        *tab = to;
        *hands = Hands::default();
        for e in &page {
            commands.entity(e).despawn_related::<Children>().with_children(|p| console::page(p, &kit, to, &save));
        }
    }
}

/// Everything that can be done to a row: its keys, its switch, a hand on the fader; and with the
/// finger on it, left and right, and YES for whatever is on or off or has a name.
#[allow(clippy::too_many_arguments)]
pub fn settings_hands(
    acts: Res<Acts>,
    open: Res<SettingsOpen>,
    tab: Res<SettingsTab>,
    desk: Res<Desk>,
    steps: Query<(&Interaction, &SettingsStep), Changed<Interaction>>,
    (finger, bands): (Res<Finger>, Query<(&Interaction, &console::Band)>),
    grooves: Query<(&Interaction, &console::Groove, &RelativeCursorPosition)>,
    mut hands: ResMut<Hands>,
    mut save: ResMut<MetaSave>,
) {
    if !open.0 {
        return;
    }
    // a click for every stop, higher the further up it is
    let click = |s: Setting, v: f32| {
        let pitch = match s.kind() {
            Kind::Slider { min, max, .. } => -5.0 + 12.0 * (v - min) / (max - min).max(1e-3),
            Kind::Toggle => 5.0 * v,
            Kind::Choice(_) => 0.0,
        };
        desk.say(Cmd::Play(Cue { pitch, ..Cue::new(Sfx::Click) }));
    };
    let mut step = None;
    for (i, s) in &steps {
        if *i == Interaction::Pressed {
            step = Some((s.setting, s.dir));
        }
    }
    if let Some((i, s)) = finger.on().and_then(|e| bands.get(e).ok()).and_then(|(i, b)| Some((i, tab.settings().get(b.0)?))) {
        let side = match acts.way() {
            Some(Way::Left) => -1.0,
            Some(Way::Right) => 1.0,
            _ if *i == Interaction::Pressed && !matches!(s.kind(), Kind::Slider { .. }) => 1.0,
            _ => 0.0,
        };
        if side != 0.0 {
            step = Some((*s, side));
        }
    }
    if let Some((s, dir)) = step {
        let was = s.get(&save);
        s.step(&mut save, dir);
        let now = s.get(&save);
        if now != was {
            click(s, now);
            save.save();
        }
    }

    let held = grooves.iter().find(|(i, _, at)| **i == Interaction::Pressed && at.normalized.is_some()).and_then(|(_, g, at)| match g.0.kind() {
        // (the same stops the keys go by)
        Kind::Slider { min, max, step } => {
            let v = min + console::Groove::along(at.normalized?.x) * (max - min);
            Some((g.0, ((v / step).round() * step).clamp(min, max)))
        }
        _ => None,
    });
    match (held, hands.held) {
        (Some((s, v)), was) => {
            if was != Some((s, v)) {
                if hands.reads(s, &save) != v {
                    click(s, v);
                }
                hands.held = Some((s, v));
                if s != Setting::UiScale && s.get(&save) != v {
                    s.set(&mut save, v);
                }
            }
        }
        (None, Some((s, v))) => {
            hands.held = None;
            if s.get(&save) != v {
                s.set(&mut save, v);
            }
            save.save();
        }
        (None, None) => {}
    }
}

/// The UI scale this window can actually give: the setting, unless the window is too small
/// to hold the UI_FIT_CANVAS at it (then the largest scale that does).
pub fn effective_ui_scale(setting: f32, window: Option<&Window>) -> f32 {
    let want = setting.clamp(UI_SCALE_MIN, UI_SCALE_MAX);
    let Some(w) = window else { return want };
    let fit = (w.width() / UI_FIT_CANVAS.0).min(w.height() / UI_FIT_CANVAS.1);
    if fit.is_finite() && fit > 0.0 { want.min(fit) } else { want }
}

/// How much bigger than the 1280x720 every screen is laid out for this window is. Without it a
/// 4K monitor got the same number of pixels of HUD as a laptop: a third of the size.
pub fn screen_scale(window: Option<&Window>) -> f32 {
    let Some(w) = window else { return 1.0 };
    let k = (w.width() / 1280.0).min(w.height() / 720.0);
    if k.is_finite() { k.clamp(1.0, 4.0) } else { 1.0 }
}

/// The UI scale before any one screen is fitted: the player's setting, as far as this window
/// can hold it, on a screen this size.
pub fn full_ui_scale(setting: f32, window: Option<&Window>) -> f32 {
    effective_ui_scale(setting, window) * screen_scale(window)
}

/// Keep Bevy's `UiScale` on the setting (§13: UI scale 75–150%), as far as the window allows
/// (and, on a menu screen, as far as that screen fits — `MenuFit`), times the size of the
/// screen. Every Val::Px in the game scales with it; the world-projected overlays (damage
/// numbers, edge markers) divide it back out of their screen positions.
///
/// Every new scale is every letter drawn again at a new size, into atlases that are never given
/// back, and a window being dragged by its corner is a new scale every frame. So it waits until
/// the window has been let go.
pub fn apply_ui_scale(
    time: Res<Time<Real>>,
    save: Res<MetaSave>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    menu_fit: Res<MenuFit>,
    mut ui_scale: ResMut<UiScale>,
    mut held: Local<Option<(Vec2, f32)>>,
) {
    let size = windows.iter().next().map_or(Vec2::ZERO, |w| w.size());
    let (last, still) = held.unwrap_or((size, f32::MAX));
    let still = if last == size { still + time.delta_secs() } else { 0.0 };
    *held = Some((size, still));
    if still < 0.15 {
        return;
    }
    let want = full_ui_scale(save.accessibility.ui_scale, windows.iter().next()) * menu_fit.0;
    if (ui_scale.0 - want).abs() > 1e-4 {
        ui_scale.0 = want;
    }
}

/// Headless self-check for the window fit: 1280x720 and the Steam Deck's 1280x800 both hold
/// the full 150%, a smaller window caps the scale at what holds the UI_FIT_CANVAS, and the
/// setting itself is never exceeded.
pub fn ui_scale_self_check() -> Result<(), String> {
    let window = |w: f32, h: f32| {
        let mut win = Window::default();
        win.resolution.set(w, h);
        win
    };
    for (w, h) in [(1280.0, 720.0), (1280.0, 800.0), (1920.0, 1080.0)] {
        let got = effective_ui_scale(UI_SCALE_MAX, Some(&window(w, h)));
        if (got - UI_SCALE_MAX).abs() > 1e-3 {
            return Err(format!("{w}x{h} should hold the UI at {UI_SCALE_MAX}, got {got}"));
        }
    }
    let small = effective_ui_scale(UI_SCALE_MAX, Some(&window(1024.0, 576.0)));
    if (small - 1.2).abs() > 1e-3 {
        return Err(format!("1024x576 should cap 150% at 120%, got {small}"));
    }
    if (effective_ui_scale(0.9, Some(&window(1920.0, 1080.0))) - 0.9).abs() > 1e-4
        || (effective_ui_scale(1.25, None) - 1.25).abs() > 1e-4
    {
        return Err("the window fit raised or ignored the setting".into());
    }
    // the same picture on every screen: 1080p is one and a half times 720p, 4K three times, an
    // ultrawide no bigger than its height, and nothing is ever drawn below its design size
    for (w, h, want) in [(1280.0, 720.0, 1.0), (1920.0, 1080.0, 1.5), (3840.0, 2160.0, 3.0), (3440.0, 1440.0, 2.0), (1024.0, 576.0, 1.0)] {
        let got = screen_scale(Some(&window(w, h)));
        if (got - want).abs() > 1e-3 {
            return Err(format!("the UI on {w}x{h} should be drawn {want} times its design size, got {got}"));
        }
    }
    Ok(())
}
