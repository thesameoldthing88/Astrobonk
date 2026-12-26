//! DOES A PAD GET EVERYWHERE? (`--dev --autodrop --reach`: every page there is, a run's first, then
//! the front of the house; `--reach title,shop` only those.) On each of them
//!
//! 1. it looks at what a pointer could press or read, and asks the finger's own rules
//!    (`ui::finger::step`) which of it the cross can get to from where the finger starts;
//! 2. it goes there: a pad that is not there (`robot`) walks the finger to every single one;
//! 3. and it wants to go home: BACK has to lead off the page, or, where he is being asked
//!    something, an answer.
//!
//! What cannot be reached and where there is no way back is printed (`REACH FAIL`), and the game
//! ends with an error; `REACH OK` if there is nothing. `--reach broken` breaks both on purpose, to
//! show that it would be seen: a button is laid over the title where no finger gets, and the shelf
//! of the tomes is deaf to BACK.
//!
//! A new page needs a stop here, and `ui::visit` or `ui::tour` has the poses. Dev-only, and not in
//! `headless.rs`.

use super::robot::{cross, Ghost, Glass, Sockets};
use super::*;
use crate::ui::finger::{route, step, Leaf, Thing};
use crate::ui::{tour, visit};
use bevy::ecs::system::SystemState;

/// The pages of a run, and the last one ends it.
const GROUND: [&str; 12] = ["cards", "cards2", "cards3", "banish", "moai", "microwave", "chest", "cursedchest", "shop", "shopsold", "pause", "lost"];
/// The pages before one.
const FRONT: [&str; 13] = ["title", "title:quests", "title:join", "title:joinport", "wardrobe", "wardrobe:locked", "wardrobe:all", "where", "where:all", "tomes", "tomes:some", "results:won", "results:gone"];

pub fn plug_in(app: &mut App) {
    if !crate::dev_flag("--reach") {
        return;
    }
    let args: Vec<String> = std::env::args().collect();
    let asked = args.iter().position(|a| a == "--reach").and_then(|i| args.get(i + 1)).filter(|a| !a.starts_with("--")).cloned().unwrap_or_default();
    let broken = asked == "broken";
    let mut stops: Vec<String> = Vec::new();
    if broken {
        stops.extend(["title", "tomes"].map(String::from));
    } else if !asked.is_empty() {
        stops.extend(asked.split(',').map(String::from));
    } else {
        if args.iter().any(|a| a == "--autodrop") {
            stops.extend(GROUND.map(String::from));
        }
        stops.extend(FRONT.map(String::from));
        // (whatever tabs there are)
        stops.extend(crate::ui::settings::SettingsTab::ALL.map(|t| format!("settings:{}", t.label().to_lowercase())));
    }
    app.insert_resource(Reach { stops, broken, ..default() }).add_systems(PreUpdate, (go.before(InputSystems), sabotage.after(Listening).before(bevy::ui::UiSystems::Focus)));
}

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Stage {
    /// The page is being put up; and it has to come to rest.
    #[default]
    Come,
    /// The finger goes from one to the next.
    Walk,
    /// And home.
    Home,
}

#[derive(Resource, Default)]
struct Reach {
    stops: Vec<String>,
    at: usize,
    stage: Stage,
    /// Seconds and frames since it began this, and since it pressed something.
    here: f32,
    frames: u32,
    still: f32,
    posed: bool,
    pad: Ghost,
    tap: Option<(GamepadButton, u32)>,
    /// What it has been to, and where the last press should have led.
    been: Vec<Entity>,
    bound: Option<Entity>,
    tries: u32,
    /// What there was when it wanted to go home, and what it has pressed for that.
    from: Option<(Leaf, usize)>,
    asked: u32,
    broken: bool,
    wrong: Vec<String>,
    walked: (usize, usize),
}

/// Something laid on a page where nothing belongs.
#[derive(Component)]
struct Litter;

/// With `--reach broken`: the tomes do not hear BACK.
fn sabotage(reach: Res<Reach>, state: Res<State<AppState>>, mut acts: ResMut<Acts>) {
    if reach.broken && *state.get() == AppState::Tomes {
        acts.spend(Act::Back);
        acts.spend(Act::Pause);
    }
}

#[allow(clippy::type_complexity)]
fn go(world: &mut World, seen: &mut SystemState<(Glass, Res<Acts>, Query<(Entity, &InheritedVisibility, &ComputedNode), With<Button>>, Query<&GlobalZIndex>, Query<&ChildOf>)>, wires: &mut SystemState<(Commands, Sockets)>) {
    let dt = world.resource::<Time<Real>>().delta_secs().min(0.25);
    let mut r = std::mem::take(&mut *world.resource_mut::<Reach>());
    let over = tick(world, seen, wires, &mut r, dt);
    if over {
        for w in &r.wrong {
            println!("REACH FAIL {w}");
        }
        println!("{} pages, {} things, {} presses", r.stops.len(), r.walked.0, r.walked.1);
        println!("REACH {}", if r.wrong.is_empty() { "OK" } else { "FAILED" });
        world.write_message(if r.wrong.is_empty() { AppExit::Success } else { AppExit::error() });
        r.at = usize::MAX;
    }
    *world.resource_mut::<Reach>() = r;
}

#[allow(clippy::type_complexity)]
fn tick(world: &mut World, seen: &mut SystemState<(Glass, Res<Acts>, Query<(Entity, &InheritedVisibility, &ComputedNode), With<Button>>, Query<&GlobalZIndex>, Query<&ChildOf>)>, wires: &mut SystemState<(Commands, Sockets)>, r: &mut Reach, dt: f32) -> bool {
    if r.at == usize::MAX {
        return false;
    }
    if r.pad.who.is_none() {
        let (mut commands, mut sockets) = wires.get_mut(world);
        r.pad.plug(&mut commands, &mut sockets);
        wires.apply(world);
        return false;
    }
    r.here += dt;
    r.still += dt;
    r.frames += 1;
    // a button that is down comes up again after two frames
    if let Some((b, frames)) = &mut r.tap {
        *frames += 1;
        if *frames > 2 {
            let b = *b;
            r.pad.button(b, false, &mut wires.get_mut(world).1);
            (r.tap, r.still) = (None, 0.0);
        }
        return false;
    }
    let Some(stop) = r.stops.get(r.at).cloned() else { return true };
    let (name, arg) = stop.split_once(':').map_or((stop.clone(), String::new()), |(n, a)| (n.into(), a.into()));

    let ground = GROUND.contains(&stop.as_str());
    if !r.posed {
        if world.get_resource::<crate::curtain::Curtain>().is_some_and(|c| !c.is_gone()) {
            r.here = 0.0;
            return false;
        }
        // (whatever was up at the last stop comes down first)
        if ground {
            tour::clear(world);
            if r.frames < 4 {
                return false;
            }
            tour::pose(world, &name, true);
        } else {
            visit::pose(world, &name, &arg);
        }
        for e in world.query_filtered::<Entity, With<Litter>>().iter(world).collect::<Vec<_>>() {
            world.despawn(e);
        }
        if r.broken && name == "title" {
            world.spawn((Litter, Button, GlobalZIndex(7), Node { position_type: PositionType::Absolute, left: Val::Px(560.0), top: Val::Px(60.0), padding: UiRect::all(Val::Px(12.0)), ..default() }, BackgroundColor(Color::WHITE))).with_child((Text::new("NOBODY GETS HERE"), TextColor(Color::BLACK)));
        }
        *r = Reach { stops: std::mem::take(&mut r.stops), wrong: std::mem::take(&mut r.wrong), pad: std::mem::take(&mut r.pad), at: r.at, posed: true, broken: r.broken, walked: r.walked, ..default() };
        return false;
    }

    let (glass, acts, buttons, layers, parents) = seen.get(world);
    let (page, leaf) = (glass.page(), glass.leaf());
    let all = glass.all();
    let on = glass.finger.on().and_then(|e| all.iter().position(|t| t.e == e));
    let called = |t: &Thing| {
        let w = glass.words(t.e);
        if w.is_empty() { format!("something at {:.0}", t.mid) } else { format!("'{w}'") }
    };
    let mut wrong: Vec<String> = Vec::new();
    let mut press: Option<GamepadButton> = None;
    let mut done = false;
    match r.stage {
        Stage::Come => {
            let up = !page.is_empty() && !leaf.is_ground() && !acts.deaf();
            if !up {
                (r.frames, r.still) = (0, 0.0);
                if r.here > 40.0 {
                    wrong.push(format!("{stop}: the page never came (it is '{page}')"));
                    done = true;
                }
            } else if !acts.on_pad() {
                // (whoever picks it up is shown where he is)
                press = Some(B::Select);
            } else if r.frames > 8 && r.still > 1.0 {
                if all.is_empty() {
                    wrong.push(format!("{stop}: there is nothing on it for a finger"));
                    done = true;
                } else if let Some(on) = on {
                    // 1. on paper
                    let reached: Vec<bool> = (0..all.len()).map(|i| route(&all, on, i).is_some()).collect();
                    wrong.extend(all.iter().zip(&reached).filter(|(_, ok)| !**ok).map(|(t, _)| format!("{stop}: no way with the finger to {}", called(t))));
                    for (e, vis, node) in &buttons {
                        let root = parents.iter_ancestors(e).last().unwrap_or(e);
                        let z = layers.get(root).map_or(0, |z| z.0);
                        if vis.get() && node.size().min_element() > 1.0 && z > leaf.layer() {
                            wrong.push(format!("{stop}: '{}' lies over the page, where no finger gets", glass.words(e)));
                        }
                    }
                    info!("REACH {stop}: {} things, from {}", all.len(), called(&all[on]));
                    r.walked.0 += all.len();
                    r.been = all.iter().zip(&reached).filter(|(_, ok)| !**ok).map(|(t, _)| t.e).collect();
                    (r.stage, r.here) = (Stage::Walk, 0.0);
                } else if r.still > 4.0 {
                    wrong.push(format!("{stop}: the finger does not come out"));
                    done = true;
                }
            }
        }
        Stage::Walk => {
            // 2. on foot
            if let Some(on) = on.filter(|_| r.still > 0.05) {
                let here = all[on];
                r.been.push(here.e);
                if r.bound.is_some_and(|b| b != here.e) {
                    r.tries += 1;
                }
                let next = (0..all.len()).filter(|i| !r.been.contains(&all[*i].e)).filter_map(|i| Some((route(&all, on, i)?, i))).min_by_key(|(w, _)| w.len());
                match next {
                    Some((ways, _)) if r.tries < 6 => {
                        r.bound = step(&all, on, ways[0].on_page()).map(|i| all[i].e);
                        r.walked.1 += 1;
                        press = Some(cross(ways[0]));
                    }
                    Some((_, i)) => {
                        wrong.push(format!("{stop}: the finger will not go to {} (it is on {})", called(&all[i]), called(&here)));
                        (r.stage, r.here) = (Stage::Home, 0.0);
                    }
                    None => (r.stage, r.here) = (Stage::Home, 0.0),
                }
            } else if r.still > 5.0 {
                wrong.push(format!("{stop}: the finger has got lost"));
                (r.stage, r.here) = (Stage::Home, 0.0);
            }
        }
        Stage::Home => {
            // 3. and home
            let now = (leaf, all.len());
            let gone = r.from.is_some_and(|f| f != now) || page.is_empty();
            if stop == "title" {
                // (this is home; but there has to be a way out of the house)
                if !all.iter().any(|t| glass.words(t.e).contains("QUIT")) {
                    wrong.push("title: nothing says QUIT".into());
                }
                done = true;
            } else if gone {
                info!("REACH {stop}: {}", ["", "BACK leads off it", "an answer leads off it", "the menu button leads off it"][r.asked.min(3) as usize]);
                done = true;
            } else if r.asked > 0 && r.still < 1.6 {
            } else if r.asked == 3 {
                wrong.push(format!("{stop}: there is no way back"));
                done = true;
            } else {
                r.from = Some(now);
                press = Some([B::East, B::South, B::Start][r.asked as usize]);
                r.asked += 1;
            }
        }
    }
    r.wrong.extend(wrong);
    if let Some(b) = press {
        r.pad.button(b, true, &mut wires.get_mut(world).1);
        r.tap = Some((b, 0));
    }
    if done {
        (r.at, r.posed, r.here, r.frames) = (r.at + 1, false, 0.0, 0);
    }
    false
}
