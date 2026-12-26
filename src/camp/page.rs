//! THE PAGES, OVER THE CAMP. The hatch is the way into the wardrobe, the shelf is where the tomes are
//! and the chart hangs on the door: the same three pages of the front of house (`ui::front`) as behind
//! the title's buttons. From here they are laid over the world he stands in instead of put in its
//! place, and closed they leave him where he stood: nothing is struck for them, and a friend goes on
//! walking about out there.
//!
//! So a page has two addresses. `AppState` is one of them (the title's), and [`Over`] the other (the
//! camp's); [`Page`] is up while either of them says so, and is what anybody hangs an `OnEnter` or a run
//! condition on. Whoever only wants to know what is in front of him asks [`Front::state`], which gives
//! the same answer for both.
//!
//! What opens a page is said to `ui::peel` like every other change of page: there is tape on the glass
//! while it is done.

use super::{Place, Touched};
use crate::messages::{Sfx, SfxMsg};
use crate::player::{LocalPlayer, PlayerRig};
use crate::run::{PlayerState, RunPhase, RunState};
use crate::save::MetaSave;
use crate::ui::menus::Selected;
use crate::ui::peel::Peel;
use crate::AppState;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// What is laid over the camp.
#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Over {
    #[default]
    Nothing,
    Wardrobe,
    Shelf,
    Chart,
}

/// A page of the front of house that can be opened from two places.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Page {
    Wardrobe,
    Shelf,
    Chart,
}

impl ComputedStates for Page {
    type SourceStates = (AppState, Over);

    fn compute((state, over): (AppState, Over)) -> Option<Self> {
        match shown(state, over) {
            AppState::CharSelect => Some(Page::Wardrobe),
            AppState::Tomes => Some(Page::Shelf),
            AppState::PlanetSelect => Some(Page::Chart),
            _ => None,
        }
    }
}

/// What is in front of him, as the title would say it.
pub fn shown(state: AppState, over: Over) -> AppState {
    match (state, over) {
        (AppState::InRun, Over::Wardrobe) => AppState::CharSelect,
        (AppState::InRun, Over::Shelf) => AppState::Tomes,
        (AppState::InRun, Over::Chart) => AppState::PlanetSelect,
        _ => state,
    }
}

/// Which page is up.
#[derive(SystemParam)]
pub struct Front<'w> {
    state: Res<'w, State<AppState>>,
    over: Option<Res<'w, State<Over>>>,
}

impl Front<'_> {
    pub fn state(&self) -> AppState {
        shown(*self.state.get(), self.over())
    }

    pub fn over(&self) -> Over {
        self.over.as_ref().map_or(Over::Nothing, |o| *o.get())
    }

    /// It is laid over the camp: whoever closes it is back there.
    pub fn at_the_camp(&self) -> bool {
        *self.state.get() == AppState::InRun && self.over() != Over::Nothing
    }
}

/// "TITLE", on the page behind BACK, when he has the camp to himself.
#[derive(Component)]
pub struct UpBtn;

/// Run condition: he is out there, with nothing in front of him.
pub fn nothing_over(over: Option<Res<State<Over>>>) -> bool {
    over.is_none_or(|o| *o.get() == Over::Nothing)
}

/// The states themselves: rules, for both games.
pub fn rules(app: &mut App) {
    app.init_state::<Over>().add_computed_state::<Page>().add_systems(OnExit(AppState::InRun), close);
}

/// And what is done with them, where there is a screen.
pub fn looks(app: &mut App) {
    app.add_systems(Update, ((open, super::door::unroll, shut_in_time, hold).chain(), back_up.before(crate::ui::panels::pause_panel)).run_if(in_state(AppState::InRun)))
        .add_systems(OnExit(Over::Wardrobe), dress)
        .add_systems(OnExit(Over::Shelf), dress)
        .add_systems(
            PostUpdate,
            look_away.after(crate::player::camera_rig).after(super::view::lean_in).after(crate::photo::Posing).before(TransformSystems::Propagate).run_if(in_state(AppState::InRun)),
        );
}

fn close(over: Res<State<Over>>, mut next: ResMut<NextState<Over>>) {
    if *over.get() != Over::Nothing {
        next.set(Over::Nothing);
    }
}

/// His hand on the hatch, or on the shelf. (The door has its own ideas: `camp::door`.)
fn open(mut touched: MessageReader<Touched>, over: Res<State<Over>>, mut peel: ResMut<Peel>, mut selected: ResMut<Selected>, mut sfx: MessageWriter<SfxMsg>) {
    for t in touched.read() {
        let page = match t.0 {
            Place::Hatch => Over::Wardrobe,
            Place::Shelf => Over::Shelf,
            _ => continue,
        };
        if *over.get() == Over::Nothing {
            selected.daily = false;
            peel.over(page);
            sfx.write(SfxMsg(Sfx::Open));
        }
    }
}

/// Everybody is on his way (a friend has gone through the door): that suit it is, then.
fn shut_in_time(run: Res<RunState>, over: Res<State<Over>>, mut peel: ResMut<Peel>, mut next: ResMut<NextState<Over>>) {
    if *over.get() != Over::Nothing && (run.between.is_some() || run.stage != crate::content::journey::CAMP) {
        peel.hold(None);
        next.set(Over::Nothing);
    }
}

/// What he picked behind the page is on him: the suit he put on, the tomes he put in his bag. A
/// sheet from scratch, because nothing has happened to him yet.
fn dress(run: Res<RunState>, save: Res<MetaSave>, mut me: Query<&mut PlayerState, With<LocalPlayer>>) {
    let Ok(mut ps) = me.single_mut() else { return };
    if run.stage == crate::content::journey::CAMP {
        *ps = PlayerState::new(run.character, &save);
    }
}

/// BACK, with nothing to get up from and nobody there but him: up again, to where one sees it all
/// from far off. The hole in the dark closes on his helmet, and it opens on his helmet, up there on the
/// edge of it (`curtain`). (In a squad the others are still there, and it is the page behind BACK: that
/// is where a session ends.)
#[allow(clippy::too_many_arguments)]
fn back_up(
    mut acts: ResMut<crate::input::Acts>,
    run: Res<RunState>,
    over: Res<State<Over>>,
    phase: Res<RunPhase>,
    role: Res<crate::net::NetRole>,
    pressed: Query<&Interaction, (Changed<Interaction>, With<UpBtn>)>,
    mut next: ResMut<NextState<AppState>>,
    mut sfx: MessageWriter<SfxMsg>,
) {
    let alone = *role == crate::net::NetRole::Solo && run.stage == crate::content::journey::CAMP && run.between.is_none();
    if !alone || *over.get() != Over::Nothing {
        return;
    }
    let button = pressed.iter().any(|i| *i == Interaction::Pressed);
    if button || (*phase == RunPhase::Playing && acts.take(crate::input::Act::Pause)) {
        next.set(AppState::MainMenu);
        sfx.write(SfxMsg(Sfx::Click));
    }
}

/// Nobody walks about behind a page.
fn hold(over: Res<State<Over>>, mut phase: ResMut<RunPhase>, mut held: Local<bool>) {
    let page = *over.get() != Over::Nothing;
    if page && *phase == RunPhase::Playing {
        *phase = RunPhase::Modal;
        *held = true;
    } else if !page && std::mem::take(&mut *held) && *phase == RunPhase::Modal {
        *phase = RunPhase::Playing;
    }
}

/// What is behind the page. The wardrobe has the inside of the ship, all over the glass, and the run's
/// camera has nothing to do. The other two are written in front of the stars: it looks up at them, from
/// where neither the world he stands on nor the Earth is in the picture.
fn look_away(over: Res<State<Over>>, time: Res<Time<Real>>, mut rig: Query<(&mut Camera, &mut Transform), With<PlayerRig>>, mut off: Local<bool>) {
    let Ok((mut cam, mut tf)) = rig.single_mut() else { return };
    let dark = *over.get() == Over::Wardrobe;
    if dark {
        *off = true;
    }
    // (only whoever has switched it off switches it on again: the title may have its hand on it)
    if *off && cam.is_active == dark {
        cam.is_active = !dark;
    }
    if !dark {
        *off = false;
    }
    if matches!(*over.get(), Over::Shelf | Over::Chart) {
        let home = crate::daynight::earth_dir();
        let out = -home;
        let drift = Quat::from_rotation_y(0.22 * (time.elapsed_secs() * 0.011).sin());
        *tf = Transform::from_translation(out * 90.0).looking_to(out, Vec3::Y);
        tf.rotation *= drift;
    }
}

/// The two ways to a page lead to the same one.
pub fn self_check() -> Result<(), String> {
    use AppState::*;
    for (state, over, page) in [
        (CharSelect, Over::Nothing, Some(Page::Wardrobe)),
        (InRun, Over::Wardrobe, Some(Page::Wardrobe)),
        (Tomes, Over::Nothing, Some(Page::Shelf)),
        (InRun, Over::Shelf, Some(Page::Shelf)),
        (PlanetSelect, Over::Nothing, Some(Page::Chart)),
        (InRun, Over::Chart, Some(Page::Chart)),
        (InRun, Over::Nothing, None),
        (MainMenu, Over::Chart, None),
        (Results, Over::Shelf, None),
    ] {
        if Page::compute((state, over)) != page {
            return Err(format!("the camp: at {state:?} with {over:?} over it the page is {:?} and not {page:?}", Page::compute((state, over))));
        }
    }
    Ok(())
}
