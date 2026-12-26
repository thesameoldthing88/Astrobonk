//! DOES A PAD GET EVERYWHERE? (`--dev --autodrop --reach`: every page there is, a run's first, then
//! the front of the house; `--reach title,shop` only those.) On each of them
//!
//! 1. it looks at what a pointer could press or read, and asks the finger's own rules
//!    (`ui::finger::step`) which of it the cross can get to from where the finger starts;
//! 2. it goes there: a pad that is not there (`robot`) walks the finger to every single one;
//! 3. it reads what is written there, and on the glass of a run: nothing smaller than [`SMALL`] and
//!    nothing cut off (somebody has this on seven inches, at arm's length);
//! 4. and it wants to go home: BACK has to lead off the page, or, where he is being asked
//!    something, an answer.
//!
//! It photographs each of them, with the pad in hand (`--photo-out PREFIX`). What cannot be reached or
//! read, and where there is no way back, is printed (`REACH FAIL`), and the game ends with an error;
//! `REACH OK` if there is nothing. `--reach broken` breaks it on
//! purpose, to show that it would be seen: a button is laid over the title where no finger gets,
//! with something small on it, and the shelf of the tomes is deaf to BACK.
//!
//! A new page needs a stop here, and `ui::visit` or `ui::tour` has the poses. Dev-only, and not in
//! `headless.rs`.

use super::robot::{cross, Ghost, Glass, Sockets};
use super::*;
use crate::ui::finger::{route, step, Leaf, Thing};
use crate::ui::{tour, visit};
use bevy::ecs::system::{SystemParam, SystemState};
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

/// The glass itself, with everything on it there can be.
const GLASS: [&str; 8] = ["full", "control", "chestside", "vendorside", "shrineside", "news", "static", "squad"];
/// The pages of a run, and the last one ends it.
const GROUND: [&str; 12] = ["cards", "cards2", "cards3", "banish", "moai", "microwave", "chest", "cursedchest", "shop", "shopsold", "pause", "lost"];
/// The pages before one; and those of them that can be laid over the camp, once more from there.
const FRONT: [&str; 17] = [
    "title", "title:quests", "title:join", "title:joinport", "wardrobe", "wardrobe:locked", "wardrobe:all", "where", "where:all", "tomes", "tomes:some", "results:won", "results:gone", "title:away", "camp:wardrobe", "camp:tomes", "camp:where:all",
];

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
            stops.extend(GLASS.map(String::from));
            stops.extend(GROUND.map(String::from));
        }
        stops.extend(FRONT.map(String::from));
        // (whatever tabs there are)
        stops.extend(crate::ui::settings::SettingsTab::ALL.map(|t| format!("settings:{}", t.label().to_lowercase())));
    }
    let out = args.iter().position(|a| a == "--photo-out").and_then(|i| args.get(i + 1)).cloned();
    app.insert_resource(Reach { stops, broken, out, ..default() }).add_systems(PreUpdate, (go.before(InputSystems), sabotage.after(Listening).before(bevy::ui::UiSystems::Focus)));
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
    /// Where it came out, what it has been to, and where the last press should have led.
    began: Option<Seen>,
    been: Vec<Seen>,
    bound: Option<Seen>,
    tries: u32,
    /// What there was when it wanted to go home, and what it has pressed for that.
    from: Option<(Leaf, usize)>,
    asked: u32,
    broken: bool,
    /// Where the pictures go.
    out: Option<String>,
    wrong: Vec<String>,
    walked: (usize, usize),
}

/// Something it has seen. A page that is laid out again (the gold strip on the chart goes along
/// with the finger) has the same thing in much the same place, and not the same entity.
#[derive(Clone, Debug)]
struct Seen {
    e: Entity,
    says: String,
    at: Vec2,
}

impl Seen {
    fn is(&self, t: &Thing, says: &str) -> bool {
        self.e == t.e || (self.says == says && self.at.distance(t.mid) < if says.is_empty() { 20.0 } else { 70.0 })
    }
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

/// Nothing that is written on the glass is smaller than this, in a window of 1280 by 720.
const SMALL: f32 = 13.0;

/// What is written, and whether it can be read.
#[derive(SystemParam)]
struct Print<'w, 's> {
    texts: Query<'w, 's, (Entity, &'static Text, &'static TextFont, &'static ComputedNode, &'static UiGlobalTransform, &'static InheritedVisibility)>,
    /// (what a blow has cost hangs in the world, and goes out of the picture with it)
    blows: Query<'w, 's, (), With<crate::ui::numbers::DamageNumber>>,
    nodes: Query<'w, 's, (&'static Node, &'static ComputedNode, &'static UiGlobalTransform)>,
    parents: Query<'w, 's, &'static ChildOf>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
}

impl Print<'_, '_> {
    fn troubles(&self, stop: &str) -> Vec<String> {
        let whole = self.windows.single().map_or(Vec2::ONE, |w| w.physical_size().as_vec2());
        let mut wrong = Vec::new();
        for (e, text, font, node, at, vis) in &self.texts {
            if !vis.get() || text.trim().is_empty() || node.size().min_element() < 1.0 || self.parents.iter_ancestors(e).any(|a| self.blows.contains(a)) {
                continue;
            }
            if font.font_size < SMALL - 0.05 {
                wrong.push(format!("{stop}: '{}' is written in {:.1}", text.as_str(), font.font_size));
            }
            let (scale, _, mid) = at.to_scale_angle_translation();
            let half = node.size() * scale.abs() * 0.5;
            // (what is folded into a list is not cut off, as long as it is only longer than that)
            let mut listed = false;
            for (n, box_, there) in self.parents.iter_ancestors(e).filter_map(|a| self.nodes.get(a).ok()) {
                let (s, _, m) = there.to_scale_angle_translation();
                let edge = box_.size() * s.abs() * 0.5;
                listed |= n.overflow.y != OverflowAxis::Visible;
                if n.overflow.x != OverflowAxis::Visible && (mid.x - m.x).abs() + half.x > edge.x + 3.0 {
                    wrong.push(format!("{stop}: '{}' is cut off by what it is on", text.as_str()));
                }
            }
            // (a line is higher than its letters)
            let ink = half * Vec2::new(1.0, 0.75);
            let off = (mid - ink).cmplt(Vec2::splat(-3.0)) | (mid + ink).cmpgt(whole + 3.0);
            if off.x || (off.y && !listed) {
                wrong.push(format!("{stop}: '{}' is off the glass ({:.0} to {:.0})", text.as_str(), mid - half, mid + half));
            }
        }
        wrong.sort();
        wrong.dedup();
        wrong
    }
}

type Eyes<'w, 's> = (Glass<'w, 's>, Res<'w, Acts>, Query<'w, 's, (Entity, &'static InheritedVisibility, &'static ComputedNode), With<Button>>, Query<'w, 's, &'static GlobalZIndex>, Print<'w, 's>);

fn go(world: &mut World, seen: &mut SystemState<Eyes>, wires: &mut SystemState<(Commands, Sockets)>) {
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

fn tick(world: &mut World, seen: &mut SystemState<Eyes>, wires: &mut SystemState<(Commands, Sockets)>, r: &mut Reach, dt: f32) -> bool {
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

    let bare = GLASS.contains(&stop.as_str());
    let ground = bare || GROUND.contains(&stop.as_str());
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
            world.spawn((Litter, Button, GlobalZIndex(7), Node { position_type: PositionType::Absolute, left: Val::Px(560.0), top: Val::Px(60.0), padding: UiRect::all(Val::Px(12.0)), ..default() }, BackgroundColor(Color::WHITE))).with_child((Text::new("NOBODY GETS HERE"), TextFont::from_font_size(9.0), TextColor(Color::BLACK)));
        }
        *r = Reach { stops: std::mem::take(&mut r.stops), wrong: std::mem::take(&mut r.wrong), pad: std::mem::take(&mut r.pad), at: r.at, posed: true, broken: r.broken, out: r.out.take(), walked: r.walked, ..default() };
        return false;
    }

    if bare {
        tour::hold(world);
    }
    let (glass, acts, buttons, layers, print) = seen.get(world);
    let (page, leaf) = (glass.page(), glass.leaf());
    let all = glass.all();
    let on = glass.finger.on().and_then(|e| all.iter().position(|t| t.e == e));
    let called = |t: &Thing| {
        let w = glass.words(t.e);
        if w.is_empty() { format!("something at {:.0}", t.mid) } else { format!("'{w}'") }
    };
    let see = |t: &Thing| Seen { e: t.e, says: glass.words(t.e), at: t.mid };
    let is = |s: &Seen, t: &Thing| s.is(t, &glass.words(t.e));
    let mut wrong: Vec<String> = Vec::new();
    let mut press: Option<GamepadButton> = None;
    let (mut done, mut shoot) = (false, false);
    match r.stage {
        Stage::Come if bare => {
            if page != "ground" {
                (r.frames, r.still) = (0, 0.0);
            } else if !acts.on_pad() {
                press = Some(B::Select);
            } else if r.frames > 8 && r.still > 2.5 {
                wrong.extend(print.troubles(&stop));
                info!("REACH {stop}: read");
                (done, shoot) = (true, true);
            }
            if r.here > 40.0 {
                wrong.push(format!("{stop}: that never came (it is '{page}')"));
                done = true;
            }
        }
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
                        let root = print.parents.iter_ancestors(e).last().unwrap_or(e);
                        let z = layers.get(root).map_or(0, |z| z.0);
                        if vis.get() && node.size().min_element() > 1.0 && z > leaf.layer() {
                            wrong.push(format!("{stop}: '{}' lies over the page, where no finger gets", glass.words(e)));
                        }
                    }
                    wrong.extend(print.troubles(&stop));
                    info!("REACH {stop}: {} things, from {}", all.len(), called(&all[on]));
                    r.walked.0 += all.len();
                    r.been = all.iter().zip(&reached).filter(|(_, ok)| !**ok).map(|(t, _)| see(t)).collect();
                    (r.stage, r.here, r.began) = (Stage::Walk, 0.0, Some(see(&all[on])));
                    shoot = true;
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
                r.been.push(see(&here));
                if r.bound.as_ref().is_some_and(|b| !is(b, &here)) {
                    r.tries += 1;
                }
                let next = (0..all.len()).filter(|i| !r.been.iter().any(|b| is(b, &all[*i]))).filter_map(|i| Some((route(&all, on, i)?, i))).min_by_key(|(w, _)| w.len());
                match next {
                    Some((ways, _)) if r.tries < 6 => {
                        r.bound = step(&all, on, ways[0].on_page()).map(|i| see(&all[i]));
                        r.walked.1 += 1;
                        press = Some(cross(ways[0]));
                    }
                    Some((_, i)) => {
                        wrong.push(format!("{stop}: the finger will not go to {} (it is on {})", called(&all[i]), called(&here)));
                        (r.stage, r.here, r.tries) = (Stage::Home, 0.0, 0);
                    }
                    None => (r.stage, r.here, r.tries) = (Stage::Home, 0.0, 0),
                }
            } else if r.still > 5.0 {
                wrong.push(format!("{stop}: the finger has got lost"));
                (r.stage, r.here, r.tries) = (Stage::Home, 0.0, 0);
            }
        }
        Stage::Home => {
            // 4. and home
            let now = (leaf, all.len());
            let gone = r.from.is_some_and(|f| f != now) || page.is_empty();
            // (an answer is what the page said first, and not whatever the finger happens to lie on)
            let began = r.began.as_ref().and_then(|b| all.iter().position(|t| is(b, t)));
            let back = on.zip(began).filter(|_| r.asked == 1).and_then(|(on, to)| route(&all, on, to)?.first().copied());
            // (a page takes a moment to go; a finger does not)
            let patience = if r.asked == 1 && r.tries > 0 { 0.05 } else { 1.6 };
            if stop == "title" {
                // (this is home; but there has to be a way out of the house)
                if !all.iter().any(|t| glass.words(t.e).contains("QUIT")) {
                    wrong.push("title: nothing says QUIT".into());
                }
                done = true;
            } else if gone {
                info!("REACH {stop}: {}", ["", "BACK leads off it", "an answer leads off it", "the menu button leads off it"][r.asked.min(3) as usize]);
                done = true;
            } else if r.asked > 0 && r.still < patience {
            } else if let Some(way) = back.filter(|_| r.tries < 40) {
                r.tries += 1;
                press = Some(cross(way));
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
    if let Some(out) = r.out.as_ref().filter(|_| shoot) {
        world.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{out}-{}.png", stop.replace(':', "-"))));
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
