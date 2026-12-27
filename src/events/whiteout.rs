//! WHITEOUT, on the Dark Moon. The picture goes.
//!
//! Snow, as on a television: it comes in from the horizon until he can see fourteen metres. The horde
//! stops where it is. Nobody bites, nobody shoots, his own hands go down. And along the whole
//! horizon, as tall as mountains, everybody he has ever been walks past ([`parade`]): one for every
//! run that has ended, up to twelve, each in the suit he wore, all of them going the same way.
//! Somebody at the other end of the line plays the tune on one finger, and does not play the rest.
//! The last of them stops, and looks at him. Then they are gone, and everybody remembers what
//! they were doing.
//!
//! **The truce** is the silence that the Cosmonaut asks for too (`bosses::Hush`): every weapon, everything
//! that is in the air, the fuse of every mushroom, the clock, the page of a new level, the radio. He
//! takes his helmet off for it, and there is nothing between him and them.
//!
//! There is nothing to win here and nothing to dodge, no line that explains it, and no joke in it.
//!
//! The seconds of it are the tune's (`sfx::sky::one_finger`): he stops in the rest between its two
//! halves, and the snow goes on the last note.

pub mod parade;

use super::{ramp, Air, Event, EventKind};
use crate::messages::Sfx;
use crate::player::Player;
use crate::run::PlayerState;
use crate::scenery::{SceneryMaterial, Tins};
use bevy::prelude::*;

/// How far he can see at the worst of it, metres, and how far off the snow is while there is none
/// between him and the horizon.
pub const SIGHT: f32 = 14.0;
const AWAY: f32 = 150.0;
/// The seconds in which it comes in, and in which it goes again; and the sky, which is the first to
/// go and the last to come back.
const CLOSES: (f32, f32) = (0.3, 2.6);
const OPENS: (f32, f32) = (12.8, 15.6);
const SKY: ((f32, f32), (f32, f32)) = ((0.0, 1.5), (14.0, 16.0));
/// While they go by nobody lifts a hand. (Four seconds, it said in the brief. It is six, because the
/// last of them has to have the time to stop.)
const SPELL: (f32, f32) = (3.5, 9.7);
/// The lens goes up to look at them, and comes down again.
const LIFTS: ((f32, f32), (f32, f32)) = ((2.3, 4.6), (9.5, 11.6));
/// He begins to take his helmet off for it (`bosses::cosmonaut::helmet_off`): as WHITEOUT has been read, and
/// so that it is gone by the time there is somebody to see.
const BARE: f32 = 2.6;
/// ...and puts it on again when the last of them has turned away: the clock would hang on his forehead.
const CLOTHED: f32 = 10.3;
/// So long after a frame of it nothing can hurt him: what was in the air as it began.
const GRACE: f32 = 0.12;

/// Somebody at the other end of the line.
pub const HEARD: [(f32, Sfx); 1] = [(3.3, Sfx::OneFinger)];

/// Nobody of the horde moves, and nobody shoots at them.
pub fn spellbound(age: f32) -> bool {
    (SPELL.0..SPELL.1).contains(&age)
}

/// Nothing is written on the glass, and nothing will be until they have gone by.
pub fn bare(age: f32) -> bool {
    (BARE..CLOTHED).contains(&age)
}

/// Not a word from anybody until they have gone by, whatever it is about.
pub fn hold_your_tongue(on: &super::On) -> bool {
    on.kind == EventKind::Whiteout && on.age < SPELL.1
}

/// How much of the stage's clock it takes: less than it lasts, for the clock stops as well.
pub fn on_the_clock(secs: f32) -> f32 {
    secs - (SPELL.1 - SPELL.0)
}

/// Nobody can aim at what he cannot see (`events_world::InStorm`: snow is as good as dust).
pub fn blind(age: f32) -> bool {
    age > CLOSES.1 && age < OPENS.0 + 0.6
}

/// How much of the sky is snow, and how far off there is nothing else, metres.
pub fn snow(age: f32) -> (f32, f32) {
    let ((a, b), (c, d)) = SKY;
    // (it comes by the same share of what is left every moment, not by so many metres: or it
    // would be here all at once)
    let shut = ramp(CLOSES.0, CLOSES.1, age) * (1.0 - ramp(OPENS.0, OPENS.1, age));
    (ramp(a, b, age) * (1.0 - ramp(c, d, age)), AWAY * (SIGHT / AWAY).powf(shut))
}

/// How far the lens has gone up, 0..1.
pub fn lift(age: f32) -> f32 {
    ramp(LIFTS.0 .0, LIFTS.0 .1, age) * (1.0 - ramp(LIFTS.1 .0, LIFTS.1 .1, age))
}

/// The band puts everything down, and leaves him to it.
pub fn still(age: f32) -> f32 {
    ramp(0.3, 2.2, age) * (1.0 - ramp(13.6, 15.8, age))
}

/// How loud the snow is: it makes room for the piano.
pub fn hiss(age: f32) -> f32 {
    ramp(0.1, 2.0, age) * (1.0 - 0.70 * ramp(2.6, 3.8, age) + 0.25 * ramp(12.4, 13.2, age)) * (1.0 - ramp(14.2, 15.8, age))
}

/// The light a television throws on a carpet, which comes from everywhere at once, and none from any
/// sun; and everything that looks down from up there has shut its eyes for this.
pub fn air(on: &super::On) -> Air {
    let (sky, _) = snow(on.age);
    Air { sun: 1.0 - 0.72 * sky, light: 1.0 + 0.75 * sky, tint: Vec3::new(0.80, 0.84, 1.0), share: 0.62 * sky, veil: Vec3::new(0.52, 0.50, 0.62).extend(0.8 * sky), shut: ramp(0.0, 0.5, on.age) }
}

pub fn register(app: &mut App) {
    app.add_systems(
        Update,
        hands_off
            .after(super::conduct)
            .before(crate::enemies::enemy_move)
            .run_if(crate::net::is_simulating)
            .run_if(in_state(crate::AppState::InRun).and(crate::world_live)),
    );
}

pub fn register_looks(app: &mut App) {
    parade::register(app);
    app.add_systems(Update, swallow.after(super::tick));
}

/// What stands out there is gone while the snow is shut: it would only be a hole in whoever walks
/// behind it. (Twice in an event, once each way: paint that changes is mixed again.)
fn swallow(event: Res<Event>, tins: Res<Tins>, mut paint: ResMut<Assets<SceneryMaterial>>) {
    let shut = event.on(EventKind::Whiteout).is_some_and(|on| on.age > CLOSES.1 && on.age < OPENS.0);
    let want = Vec4::new(if shut { SIGHT + 0.6 } else { 0.0 }, 0.0, 0.0, 0.0);
    for tin in tins.of(EventKind::Whiteout.row().world) {
        if paint.get(tin).is_some_and(|m| m.extension.scenery.swallowed != want) {
            if let Some(m) = paint.get_mut(tin) {
                m.extension.scenery.swallowed = want;
            }
        }
    }
}

/// HOST: and what was already on its way to somebody goes through him.
fn hands_off(event: Res<Event>, mut squad: Query<&mut PlayerState, With<Player>>) {
    if event.truce() {
        for mut ps in &mut squad {
            ps.iframes = ps.iframes.max(GRACE);
        }
    }
}

pub fn self_check() -> Result<(), String> {
    let row = EventKind::Whiteout.row();
    // nobody is held before there is anything to look at, or once it is leaving
    if SPELL.0 < CLOSES.1 || SPELL.1 > OPENS.0 || SPELL.1 - SPELL.0 < 4.0 || OPENS.0 > row.secs - row.out + 0.8 {
        return Err("whiteout: they stand still at the wrong moment".into());
    }
    let mut was = AWAY;
    for i in 0..=320 {
        let age = i as f32 * 0.05;
        let (sky, far) = snow(age);
        if !(0.0..=1.0).contains(&sky) || !(SIGHT - 0.01..=AWAY + 0.01).contains(&far) || (far - was).abs() > 14.0 {
            return Err(format!("whiteout: at {age:.2} s there is {sky:.2} of snow from {far:.1} m"));
        }
        was = far;
        if spellbound(age) && (far - SIGHT).abs() > 0.1 {
            return Err(format!("whiteout: they stand still at {age:.2} s, and it is not all there"));
        }
    }
    if snow(0.0) != (0.0, AWAY) || snow(row.secs).0 > 0.0 || still(row.secs) > 0.0 || hiss(row.secs) > 0.0 || lift(row.secs) > 0.0 {
        return Err("whiteout: something of it stays behind".into());
    }
    parade::self_check()
}
