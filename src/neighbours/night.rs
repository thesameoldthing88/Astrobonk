//! Who comes out after dark. The spawn tables (`content::enemies`) say who comes over the horizon on
//! which world; three of the neighbours do not keep to that: the gnomes come wherever it is night,
//! the librarian with The Static (and to the Dark Moon, where it always hums a little), and once in
//! a while there is a piñata. They are few, they cost the director nothing, and they have dice of
//! their own, so the horde he sends is the same with them or without.

use super::*;
use crate::content::planets::PlanetKind;
use crate::daynight::Sun;
use crate::run::scaling::{self, Scaling};
use rand::rngs::StdRng;
use rand::SeedableRng;

#[derive(Resource)]
pub struct NightShift {
    of: Option<(u64, usize)>,
    dice: StdRng,
    /// Seconds to the next of each.
    gnome: f32,
    herald: f32,
    party: f32,
    /// How long somebody has been out in the dark by now.
    dark: f32,
}

impl Default for NightShift {
    fn default() -> Self {
        Self { of: None, dice: StdRng::seed_from_u64(0), gnome: 0.0, herald: 0.0, party: 0.0, dark: 0.0 }
    }
}

impl NightShift {
    /// Nobody for a while (a film brings its own cast).
    pub fn hold(&mut self) {
        (self.gnome, self.herald, self.party) = (60.0, 60.0, 60.0);
    }
}

/// HOST: knock knock.
#[allow(clippy::too_many_arguments)]
pub fn shift(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    run: Res<RunState>,
    astro: Astronauts,
    crowd: Query<&Enemy>,
    mut s: ResMut<NightShift>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let here = Some((run.run_seed, run.stage));
    if s.of != here {
        let mut dice = StdRng::seed_from_u64(run.run_seed ^ 0x0A17_E77E ^ (run.stage as u64) << 32);
        let party = dice.gen_range(30.0..80.0);
        *s = NightShift { of: here, dice, gnome: 5.0, herald: 14.0, party, dark: 0.0 };
    }
    let marks = astro.marks();
    if marks.is_empty() {
        return;
    }
    let sun = Sun::of(&run);
    let mix = scaling::mix_secs(run.timer, run.stage);
    let home = planet.kind == PlanetKind::DarkMoon;
    let sc = Scaling::for_run(&run, marks.len());
    let s = &mut *s;
    // whoever of them is out in the dark; if they all have the sun, anybody
    let out: Vec<Mark> = marks.iter().copied().filter(|m| sun.is_night(m.dir)).collect();
    let night = !out.is_empty();
    let these = if night { &out } else { &marks };
    let m = these[s.dice.gen_range(0..these.len())];
    s.dark = if night { s.dark + dt } else { 0.0 };
    // (counting is only worth it when somebody is due)
    let count = |kind: EnemyKind| crowd.iter().filter(|e| e.kind == kind).count() as u32;
    let turn_up = |kind: EnemyKind, band: (f32, f32), spread: f32, dark: bool, dice: &mut StdRng, commands: &mut Commands| -> bool {
        // somewhere in front of him, if there is room
        for _ in 0..6 {
            let way = Quat::from_axis_angle(m.dir, dice.gen_range(-spread..spread)) * m.gaze;
            let dir = sphere::offset_dir(m.dir, way, crate::reach::over(dice.gen_range(band.0..band.1), planet.radius), planet.radius);
            if (dark && !sun.is_night(dir)) || props.resolve(dir, 0.0, 1.2, planet.radius).is_some() {
                continue;
            }
            enemies::spawn_enemy_at(commands, &assets, &planet, kind, dir, false, &sc, dice);
            return true;
        }
        false
    };
    let from = if home { NIGHT_FROM * 0.5 } else { NIGHT_FROM };
    if night && mix >= from && !run.static_active {
        s.gnome -= dt;
        if s.gnome <= 0.0 {
            s.gnome = s.dice.gen_range(14.0..22.0);
            // one at first; then you look again
            let most = (1 + (s.dark / 30.0) as u32).min(GNOME_CAP);
            if count(EnemyKind::Tidewalker) < most && turn_up(EnemyKind::Tidewalker, GNOME_SPAWN_ARC, 0.8, true, &mut s.dice, &mut commands) {
                told.after_dark[0] += 1;
            }
        }
        s.party -= dt;
        if s.party <= 0.0 {
            s.party = if home { s.dice.gen_range(80.0..130.0) } else { s.dice.gen_range(180.0..300.0) };
            if count(EnemyKind::GlowsporeHorror) == 0 && turn_up(EnemyKind::GlowsporeHorror, PINATA_SPAWN_ARC, 0.7, false, &mut s.dice, &mut commands) {
                told.after_dark[2] += 1;
            }
        }
    }
    if run.static_active || (home && mix >= NIGHT_FROM * 0.75) {
        s.herald -= dt;
        if s.herald <= 0.0 {
            s.herald = s.dice.gen_range(55.0..85.0);
            if count(EnemyKind::StaticHerald) == 0 && turn_up(EnemyKind::StaticHerald, HERALD_SPAWN_ARC, 0.9, false, &mut s.dice, &mut commands) {
                told.after_dark[1] += 1;
            }
        }
    }
}
