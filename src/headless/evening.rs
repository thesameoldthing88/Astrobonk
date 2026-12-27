//! `--evening [--coop2]`: an evening at the camp (`camp`), without a picture. He wakes up on his slab
//! and gets up by himself; he sits down in front of the television, and gets up again; he hits the one
//! who is there to be hit, and nothing comes of it; he knocks on the mast, once there is one; and he goes
//! out by the door, into a run like any other. Whatever was promised about any of it
//! (`docs/ACT_THREE.md` §3) is asked as it happens, and one thing not kept is a FAIL. With `--coop2`
//! there is a friend, who takes the other chair and has his hand on the door first.

use crate::camp::{door::Ready, Dummy, Host, Place, Sparring, Stirred};
use crate::combat::Projectile;
use crate::content::journey::{self, Part, CAMP};
use crate::enemies::Enemy;
use crate::input::Act;
use crate::interact::{InteractKind, InteractPrompt, Interactable, Pot, Thing, Use};
use crate::messages::HitMsg;
use crate::player::{InputIntent, LocalPlayer, Player, PlayerId};
use crate::run::{PlayerState, RunState};
use crate::sphere;
use crate::worlds::camp::{self as ground, Spot, RADIUS, SEATS};
use crate::worn::{Parts, Shine};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Does {
    #[default]
    Wakes,
    Sits,
    /// The friend would like the same chair, and gets the next one.
    Friend,
    GetsUp,
    /// Over to the rock, on his own two feet.
    Walks,
    Spars,
    WalksOff,
    Knocks,
    /// The friend has his hand on the door, and has it there again.
    Waits,
    Goes,
    Runs,
    Over,
}

#[derive(Resource, Default)]
pub struct Evening {
    /// (and the bot keeps still)
    pub on: bool,
    squad: bool,
    does: Does,
    t: f32,
    /// He sat when it began; how often the one with the wig was hit; and what he had then.
    sat: bool,
    hits: u32,
    late: u32,
    had: Option<(u32, u64, u32)>,
    said: String,
    fails: Vec<String>,
}

impl Evening {
    pub fn over(&self) -> bool {
        self.on && self.does == Does::Over
    }

    fn next(&mut self, does: Does) {
        (self.does, self.t) = (does, 0.0);
    }

    fn need(&mut self, kept: bool, what: impl Into<String>) {
        if !kept {
            self.fails.push(format!("{:?}: {}", self.does, what.into()));
        }
    }
}

pub fn plugin(app: &mut App) {
    let has = |f: &str| std::env::args().any(|a| a == f);
    let on = has("--evening");
    app.insert_resource(Evening { on, squad: has("--coop2"), ..default() });
    if on {
        app.add_systems(
            Update,
            strolls.after(super::bot_drive).after(crate::player::gather_local_input).before(crate::camp::sit).before(crate::interact::interact_system).before(crate::interact::resolve_uses).run_if(crate::playing),
        );
    }
}

fn stand(p: &mut Player, at: Spot) {
    super::pin(p, ground::spot(at));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn strolls(
    time: Res<Time>,
    mut eve: ResMut<Evening>,
    run: Res<RunState>,
    (sparring, stirred, host, ready): (Res<Sparring>, Res<Stirred>, Res<Host>, Res<Ready>),
    prompt: Res<InteractPrompt>,
    mut men: Query<(&PlayerId, &mut Player, &mut PlayerState, &mut InputIntent, Has<LocalPlayer>)>,
    things: Query<(&Thing, &Interactable)>,
    horde: Query<&Enemy, Without<Pot>>,
    dummy: Query<(Entity, &Enemy), With<Dummy>>,
    shots: Query<(), With<Projectile>>,
    mut blows: MessageReader<HitMsg>,
    mut acts: ResMut<crate::input::Acts>,
    mut uses: MessageWriter<Use>,
) {
    let eve = &mut *eve;
    if eve.does == Does::Over {
        return;
    }
    eve.t += time.delta_secs();
    let t = eve.t;
    if t > 20.0 {
        eve.need(false, "nothing came of it in twenty seconds");
        eve.next(Does::Over);
        return;
    }
    let far = |a: Vec3, b: Spot| sphere::arc_dist(a, ground::spot(b), RADIUS);
    let hit = dummy.single().map_or(0, |(he, _)| blows.read().filter(|h| h.target == he).count() as u32);
    // (nothing that is true of this place is true only for a moment)
    if run.stage == CAMP {
        eve.need(run.elapsed == 0.0 && run.kills == 0 && run.result.is_none(), format!("a run is going on here: {:.1} s, {} bonks", run.elapsed, run.kills));
        eve.need(horde.iter().next().is_none(), "somebody walks about here who is nobody's friend");
        eve.need(dummy.iter().count() == 1, format!("{} of them wear a wig", dummy.iter().count()));
        if eve.fails.len() > 8 {
            eve.next(Does::Over);
            return;
        }
    }
    let (mut me, mut friend) = (None, None);
    for man in &mut men {
        let seat = if man.4 { &mut me } else { &mut friend };
        *seat = Some(man);
    }
    let Some((_, mut p, mut ps, mut intent, _)) = me else { return };

    match eve.does {
        Does::Wakes => {
            eve.sat |= p.sat;
            eve.need(far(p.dir, (0.0, 0.0)) < 0.6, format!("he wakes up {:.1} m from his slab", far(p.dir, (0.0, 0.0))));
            if t > 0.3 && !p.sat || t > 5.0 {
                eve.need(eve.sat, "he wakes up standing");
                eve.need(!p.sat, "he never gets up by himself");
                eve.need(t > 0.8, format!("he sat there for {t:.1} s and was off"));
                eve.need(things.iter().any(|(id, i)| *id == Thing::WAY_OUT && i.kind == InteractKind::Teleporter && !i.used), "the door is shut");
                eve.next(Does::Sits);
            }
        }
        Does::Sits => {
            if !p.sat && t < 1.5 {
                stand(&mut p, (SEATS[0].0 - 0.9, SEATS[0].1 - 0.6));
                acts.poke(Act::Use);
            }
            if t > 0.4 && t < 0.5 {
                eve.need(p.sat || prompt.0.as_deref() == Some(Place::Set.says()), format!("before a chair he reads {:?}", prompt.0));
            }
            if t > 2.5 {
                let off = SEATS.iter().map(|s| far(p.dir, *s)).fold(f32::MAX, f32::min);
                eve.need(p.sat && off < 0.05, format!("he sits: {}, and {off:.2} m from any chair", p.sat));
                let glass = ground::spot(ground::SET);
                eve.need(p.facing.dot((glass - p.dir * glass.dot(p.dir)).normalize_or_zero()) > 0.97, "he sits with his back to the picture");
                eve.next(if eve.squad { Does::Friend } else { Does::GetsUp });
            }
        }
        Does::Friend => {
            let Some((_, mut f, _, mut his, _)) = friend else { return };
            // the seat he is on is number one or two; the friend asks for that very one first
            let mine = (0..SEATS.len()).min_by(|a, b| far(p.dir, SEATS[*a]).total_cmp(&far(p.dir, SEATS[*b]))).unwrap_or(0);
            if t < 1.5 {
                stand(&mut f, (2.4, 1.6));
                his.seat = mine as u8 + 1;
                eve.need(!f.sat, "two of them sit on one chair");
            } else if t < 3.5 {
                his.seat = ((mine + 1) % 2) as u8 + 1;
            } else {
                let apart = sphere::arc_dist(p.dir, f.dir, RADIUS);
                eve.need(p.sat && f.sat && (0.9..2.0).contains(&apart), format!("they sit: {} and {}, {apart:.1} m from one another", p.sat, f.sat));
                his.seat = 0;
                eve.next(Does::GetsUp);
            }
        }
        Does::GetsUp => {
            intent.wish = if t < 0.3 { p.facing } else { Vec3::ZERO };
            if t > 0.8 {
                eve.need(!p.sat, "he takes a step, and goes on sitting");
                eve.had = Some((ps.level, ps.gold, ps.weapons.iter().map(|w| w.level).sum()));
                eve.next(Does::Walks);
            }
        }
        Does::Walks => {
            let to = ground::spot((0.0, 1.6));
            intent.wish = (to - p.dir * to.dot(p.dir)).normalize_or_zero();
            let left = far(p.dir, (0.0, 1.6));
            if left < 0.7 || t > 5.0 {
                eve.need(left < 0.7, format!("it is {left:.1} m to where he wants to go, and he does not get there"));
                intent.wish = Vec3::ZERO;
                eve.next(Does::Spars);
            }
        }
        Does::Spars => {
            stand(&mut p, (ground::DUMMY.0 - 1.6, ground::DUMMY.1 + 1.2));
            eve.hits += hit;
            if t > 6.0 {
                eve.need(sparring.who.contains(&0), "he stands in front of the one with the wig, and is not said to");
                eve.need(eve.hits >= 3, format!("in six seconds he hit him {} times", eve.hits));
                eve.need(stirred.dummy.0 < 3.0, "he was hit, and does not rock");
                let has = (ps.level, ps.gold, ps.weapons.iter().map(|w| w.level).sum());
                eve.need(eve.had == Some(has), format!("he had {:?} and has {has:?}", eve.had));
                eve.need(dummy.iter().all(|(_, e)| e.hp > 0.0), "one can kill the one with the wig");
                eve.next(Does::WalksOff);
            }
        }
        Does::WalksOff => {
            stand(&mut p, (0.0, 1.0));
            if t > 3.0 {
                eve.late += hit;
            }
            if t > 6.0 {
                eve.need(eve.late == 0 && shots.is_empty(), format!("nobody is near him, he was hit {} times and {} shots are in the air", eve.late, shots.iter().count()));
                eve.next(Does::Knocks);
            }
        }
        Does::Knocks => {
            stand(&mut p, (ground::MAST.0 - 1.3, ground::MAST.1));
            if t < 1.0 {
                // nothing stands there yet that one could knock on
                eve.need(t < 0.2 || prompt.0.as_deref() != Some(Place::Mast.says()), "he is asked to knock on a mast that is not there");
            } else if t < 1.2 {
                ps.worn.parts = Parts::default().with(Part::Feeler, Shine::Scuffed);
            } else if t < 2.0 {
                eve.need(t < 1.4 || host.0 == ps.worn.parts, "it is not the host's mast");
            } else {
                acts.poke(Act::Use);
                if stirred.mast < 0.2 {
                    eve.next(if eve.squad { Does::Waits } else { Does::Goes });
                }
            }
        }
        Does::Waits => {
            stand(&mut p, (0.0, 1.0));
            if (0.2..0.25).contains(&t) || (1.2..1.25).contains(&t) {
                uses.write(Use { by: 1, thing: Thing::WAY_OUT, paid: 0 });
            }
            if t > 3.0 {
                eve.need(ready.is(1) && !ready.is(0) && ready.of == 2, format!("he has had his hand on the door twice, and it is {:?}", *ready));
                eve.need(run.between.is_none(), "he took the host with him before he was ready");
                eve.next(Does::Goes);
            }
        }
        Does::Goes => {
            if run.between.is_none() && run.stage == CAMP {
                let door = ground::spot((0.0, 0.0)).lerp(crate::door::stands(crate::content::planets::PlanetKind::Camp), 0.86).normalize();
                super::pin(&mut p, door);
                if let Some(said) = prompt.0.as_ref().filter(|_| t > 0.3) {
                    eve.said.clone_from(said);
                    acts.poke(Act::Use);
                }
            } else if run.stage != CAMP {
                let want = if eve.squad { "[use] I am ready" } else { "[use] Go through the door" };
                eve.need(eve.said == want, format!("at the door he read {:?}", eve.said));
                eve.need(run.stage == 0 && run.from == 0, format!("the door leads to {}, and the run is said to have begun at {}", run.stage, run.from));
                eve.need((run.timer - journey::clock(0)).abs() < 1.0, format!("the clock says {:.1}", run.timer));
                eve.need(!p.sat && ps.level == 1, format!("he sits: {}, on level {}", p.sat, ps.level));
                eve.next(Does::Runs);
            }
        }
        Does::Runs => {
            if t > 6.0 {
                eve.need(horde.iter().next().is_some() && run.elapsed > 3.0, format!("{} of them after six seconds, and the run is {:.1} s old", horde.iter().count(), run.elapsed));
                eve.need(dummy.is_empty(), "the one with the wig has come along");
                eve.next(Does::Over);
            }
        }
        Does::Over => {}
    }
}

pub fn report(world: &World) -> bool {
    let eve = world.resource::<Evening>();
    if !eve.on {
        return true;
    }
    let mut fails = eve.fails.clone();
    if !eve.over() {
        fails.push(format!("he got as far as {:?}", eve.does));
    }
    if fails.is_empty() {
        println!("EVENING OK: {} woke up, sat down, hit him {} times, knocked, and went ({:?})", if eve.squad { "two of them" } else { "he" }, eve.hits, eve.said);
    }
    for f in &fails {
        println!("FAIL: the evening: {f}");
    }
    fails.is_empty()
}
