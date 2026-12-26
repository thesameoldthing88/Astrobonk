//! What they sound like, where they are. Like `foley` it only looks: at their states, which every
//! machine has (`EnemyVis`), and at what was said of them (`NeighbourFxMsg`), so a joiner hears
//! the answering machine from HIS side of it. The gnomes have nothing in here but his own heart.

use super::*;
use crate::audio::{Desk, Ear};
use crate::foley::Going;
use crate::messages::{Sfx, SfxAt};
use crate::mixer::Cmd;
use crate::sfx::Hold;
use std::collections::HashMap;

/// What the place does to the man in the suit: read by the band's conductor (`music::conduct`).
#[derive(Resource, Clone, Copy, Default, PartialEq, Debug)]
pub struct Nerves {
    /// How quiet it is, 0..1: how near he is to a librarian.
    pub library: f32,
    /// How near somebody stands who has no business to be standing there, 0..1.
    pub watched: f32,
}

/// Further off than this a heart does not know about a gnome.
const UNEASY: f32 = 20.0;

/// EVERY machine with ears: what it is like to be him, just now.
pub fn nerves(
    planet: Option<Res<CurrentPlanet>>,
    me: Query<(&Player, &InputIntent, Has<Held>), With<LocalPlayer>>,
    q: Query<(&Enemy, &EnemyVis)>,
    mut nerves: ResMut<Nerves>,
) {
    let mut now = Nerves::default();
    if let (Some(planet), Ok((p, intent, held))) = (planet, me.single()) {
        for (e, vis) in &q {
            let far = sphere::arc_dist(p.dir, e.dir, planet.radius);
            match e.kind {
                EnemyKind::StaticHerald if e.hp > 0.0 => {
                    let (outer, inner) = HERALD_HUSH;
                    let k = ((outer - far) / (outer - inner)).clamp(0.0, 1.0);
                    now.library = now.library.max(k * k * (3.0 - 2.0 * k));
                }
                // (stone is nobody. And it is worse behind one's back)
                EnemyKind::Tidewalker if vis.state & gnome::STONE == 0 => {
                    let ahead = flat(e.dir - p.dir, p.dir).dot(flat(intent.forward, p.dir)) > 0.35;
                    let k = (1.0 - (far - 3.0) / (UNEASY - 3.0)).clamp(0.0, 1.0);
                    now.watched = now.watched.max(k * if ahead { 0.55 } else { 1.0 });
                }
                _ => {}
            }
        }
        if held {
            // somebody has got hold of him. It is very quiet; even his heart is
            now = Nerves { library: 1.0, watched: 0.0 };
        }
    }
    nerves.set_if_neq(now);
}

/// EVERY machine with ears.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn hear(
    desk: Res<Desk>,
    ear: Ear,
    planet: Option<Res<CurrentPlanet>>,
    (going, hush): (Going, Res<crate::bosses::Hush>),
    mut said: MessageReader<NeighbourFxMsg>,
    q: Query<(Entity, &Enemy, &EnemyVis, &PoseMemo, &Transform), Without<Buried>>,
    stones: Query<&Transform, Added<gnome::StoneGnome>>,
    mut at: MessageWriter<SfxAt>,
    (mut was, mut motor): (Local<HashMap<Entity, u8>>, Local<(f32, f32)>),
) {
    let Some(planet) = planet else {
        said.clear();
        return;
    };
    let mut say = |sfx: Sfx, pos: Vec3, db: f32, pitch: f32| {
        at.write(SfxAt { db, pitch, ..SfxAt::new(sfx, pos) });
    };
    for m in said.read() {
        match m.fx {
            // (the smaller they are, the higher they pop)
            NeighbourFx::Opened { dir, size } => say(Sfx::Nest, planet.surface_point(dir), -2.5 * size as f32, 4.0 * size as f32),
            NeighbourFx::Coughed { dir } => say(Sfx::Choke, planet.surface_point(dir), 0.0, 0.0),
            NeighbourFx::Burst { dir, full } => say(Sfx::Bag, planet.surface_point(dir), 4.0 * full - 2.0, 2.0 - 5.0 * full),
            NeighbourFx::Points { from, .. } => say(Sfx::Shush, planet.surface_point(from), 0.0, 0.0),
            NeighbourFx::Sweet { dir } => say(Sfx::Sweets, planet.surface_point(dir), 0.0, 0.0),
            NeighbourFx::PartyOver { dir, broke } => {
                let pos = planet.surface_point(dir);
                if broke {
                    say(Sfx::Boon, pos, 2.0, 0.0);
                    say(Sfx::Pot, pos, 4.0, 2.0);
                } else {
                    // gone, laughing
                    say(Sfx::Giggle, pos, 7.0, 0.0);
                }
            }
            // (the last one it takes)
            NeighbourFx::Unplugged { dir, .. } => {
                let pos = planet.surface_point(dir);
                say(Sfx::Pot, pos, 1.0, 5.0);
                say(Sfx::Beep, pos, 1.0, -9.0);
            }
            // those are his to be surprised about
            NeighbourFx::Thrown { .. } | NeighbourFx::Grabbed { .. } => {}
        }
    }
    let on = going.on() && !hush.0;
    was.retain(|e, _| q.contains(*e));
    let mut want = (0.0f32, 1.0f32);
    for (id, e, vis, memo, tf) in &q {
        if !is_one(e.kind) {
            continue;
        }
        let before = was.insert(id, vis.state);
        let new = before.is_some_and(|b| b != vis.state);
        let pos = tf.translation;
        match (e.kind, vis.state) {
            (EnemyKind::ChorusNode, n) if new => {
                // each a hair higher than the last: it is filling up
                say(Sfx::Beep, pos, 0.0, 0.10 * n.min(20) as f32);
                if crate::dev_flag("--netlog") {
                    let (pan, db) = ear.place(pos);
                    info!("NEIGHBOUR beep {n}: pan {pan:+.2}, {db:.1} dB, {:.0} m off", ear.far(pos));
                }
            }
            (EnemyKind::OrbiterWisp, wisp::AIMS) if new => say(Sfx::Sonar, pos, 0.0, 0.0),
            (EnemyKind::OrbiterWisp, wisp::DIZZY) if new => {
                say(Sfx::Bonk, pos, -3.0, 5.0);
                say(Sfx::Ping, pos, 3.0, -4.0);
            }
            (EnemyKind::OrbiterWisp, wisp::CIRCLES) if new && before == Some(wisp::AIMS) => say(Sfx::Pew, pos, 5.0, -5.0),
            (EnemyKind::StaticHerald, _) if before.is_none() && ear.far(pos) < HERALD_HUSH.0 + 20.0 => say(Sfx::Shush, pos, -2.0, -1.0),
            (EnemyKind::GlowsporeHorror, pinata::RUNS) if new => say(Sfx::Giggle, pos, 0.0, 2.0),
            // (it has thought of something)
            (EnemyKind::GlowsporeHorror, pinata::BOLTS) if before == Some(pinata::RUNS) => say(Sfx::Giggle, pos, 2.0, 5.0),
            _ => {}
        }
        // the motor: up to speed, and down again
        if e.kind == EnemyKind::Graviton && on && e.hp > 0.0 {
            let (level, rate) = match vis.state {
                vacuum::WINDS_UP => {
                    let t = (memo.age / VAC_WINDUP).clamp(0.0, 1.0);
                    (0.25 + 0.55 * t, 0.42 + 0.58 * t)
                }
                vacuum::BREATHES => (1.0, 1.0 + 0.10 * (memo.age / VAC_BREATH).clamp(0.0, 1.0)),
                vacuum::RESTS if memo.age < 0.7 => (0.5 * (1.0 - memo.age / 0.7), 1.0 - 0.65 * memo.age / 0.7),
                _ => (0.0, 1.0),
            };
            let level = level * 10f32.powf(ear.place(pos).1 / 26.0);
            if level > want.0 {
                want = (level, rate);
            }
        }
    }
    if (want.0 - motor.0).abs() > 0.04 || (want.0 == 0.0) != (motor.0 == 0.0) || (want.0 > 0.0 && (want.1 - motor.1).abs() > 0.03) {
        *motor = want;
        desk.say(Cmd::Hold(Hold::Suction, want.0, want.1));
    }
    // (the day has got to one: the only noise they ever make, and it is a stone's)
    for tf in &stones {
        say(Sfx::Gavel, tf.translation, -13.0, 4.0);
    }
}

/// EVERY machine with ears: what she makes of them, on the radio. (Whether she gets a word in is
/// the radio's business: `voice::RULES`.)
#[allow(clippy::too_many_arguments)]
pub fn remarks(
    time: Res<Time>,
    planet: Option<Res<CurrentPlanet>>,
    going: Going,
    nerves: Res<Nerves>,
    me: Query<&Player, With<LocalPlayer>>,
    q: Query<(Entity, &Enemy, &EnemyVis)>,
    mut said: MessageReader<NeighbourFxMsg>,
    mut control: ResMut<crate::voice::Control>,
    (mut wait, mut first): (Local<f32>, Local<HashMap<Entity, f32>>),
) {
    let (Some(planet), Ok(p)) = (planet, me.single()) else {
        said.clear();
        return;
    };
    let far = |d: Vec3| sphere::arc_dist(p.dir, d, planet.radius);
    for m in said.read() {
        match m.fx {
            NeighbourFx::Opened { dir, .. } if far(dir) < 16.0 => control.moment("nest"),
            _ => {}
        }
    }
    *wait -= time.delta_secs();
    if *wait > 0.0 || !going.on() {
        return;
    }
    *wait = 0.5;
    first.retain(|e, _| q.contains(*e));
    for (id, e, vis) in &q {
        let far = far(e.dir);
        match e.kind {
            // (what she says has to be true)
            EnemyKind::Tidewalker if vis.state & gnome::STONE == 0 => {
                let was = *first.entry(id).or_insert(far);
                if far < was - 12.0 && far < 28.0 {
                    control.moment("gnome");
                }
            }
            EnemyKind::ChorusNode if vis.state >= 2 && far < 30.0 => control.moment("node"),
            EnemyKind::Graviton if vis.state == vacuum::BREATHES && far < VAC_REACH + 4.0 => control.moment("vacuum"),
            EnemyKind::GlowsporeHorror if vis.state == pinata::RUNS && far < 20.0 => control.moment("pinata"),
            EnemyKind::StaticHerald if nerves.library > 0.6 => control.moment("library"),
            _ => {}
        }
    }
}

/// For `main.rs` alone: the headless game has no ears.
pub struct NeighbourNoise;

impl Plugin for NeighbourNoise {
    fn build(&self, app: &mut App) {
        app.init_resource::<Nerves>()
            .add_systems(
                Update,
                (nerves, hear, remarks.before(crate::voice::cue_the_actors).run_if(crate::bosses::loud)).after(look::pose).before(crate::foley::play_placed).run_if(in_state(crate::AppState::InRun)),
            )
            .add_systems(OnExit(crate::AppState::InRun), |mut n: ResMut<Nerves>, desk: Res<Desk>| {
                *n = Nerves::default();
                desk.say(Cmd::Hold(Hold::Suction, 0.0, 1.0));
            });
    }
}
