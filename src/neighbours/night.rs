//! Who comes out after dark. The spawn tables (`content::enemies`) say who comes over the horizon on
//! which world; three of the neighbours do not keep to that: the gnomes come wherever it is night,
//! the librarian with The Static (and to the Dark Moon, where it always hums a little), and once in
//! a while there is a piñata. They are few, they cost the director nothing, and they have dice of
//! their own, so the horde he sends is the same with them or without.

use super::lens::Between;
use super::*;
use crate::content::planets::PlanetKind;
use crate::daynight::Sun;
use crate::interact::{ChargeShrine, Interactable, RewardCache};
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
    /// How long somebody has been out in the dark by now. (In the light it wears off, by and by.)
    dark: f32,
    /// How long in the dark until one of the gnomes, whichever, may put out a hand.
    nerve: f32,
}

impl Default for NightShift {
    fn default() -> Self {
        Self { of: None, dice: StdRng::seed_from_u64(0), gnome: 0.0, herald: 0.0, party: 0.0, dark: 0.0, nerve: 0.0 }
    }
}

impl NightShift {
    /// Nobody for a while (a film brings its own cast), and those who are here know no shame.
    pub fn hold(&mut self) {
        (self.gnome, self.herald, self.party) = (60.0, 60.0, 60.0);
        self.nerve = 0.0;
    }

    /// Not again for about so long.
    pub fn nerve(&mut self, secs: f32) {
        self.nerve = secs * self.dice.gen_range(0.8..1.25);
    }

    pub fn dares(&self) -> bool {
        self.nerve <= 0.0
    }

    /// Nobody has been on this shift yet.
    pub fn fresh(&self) -> bool {
        self.of.is_none() && self.gnome == 0.0
    }
}

/// What makes somebody stop, wherever he was going: a chest, a shrine, a man with a coat, a friend
/// who lies there. Whoever wants to be there when he does goes and stands beside it.
#[derive(SystemParam)]
pub struct Haunts<'w, 's> {
    things: Query<'w, 's, (&'static Transform, &'static Interactable), Without<Enemy>>,
    rings: Query<'w, 's, (&'static Transform, &'static ChargeShrine), Without<Enemy>>,
    cache: Query<'w, 's, &'static Transform, (With<RewardCache>, Without<Enemy>)>,
}

impl Haunts<'_, '_> {
    fn all(&self, astro: &Astronauts) -> Vec<Vec3> {
        let things = self.things.iter().filter(|(_, i)| !i.used).map(|(tf, _)| tf);
        let rings = self.rings.iter().filter(|(_, c)| !c.done).map(|(tf, _)| tf);
        things.chain(rings).chain(&self.cache).map(|tf| tf.translation.normalize_or(Vec3::Y)).chain(astro.down()).collect()
    }
}

/// Where a gnome turns up, for `m`: beside something he may be about to stop at, or over the edge of
/// the world in front of him. In the dark, and out of everybody's sight.
fn somewhere(m: &Mark, marks: &[Mark], haunts: &[Vec3], views: &[View], between: &Between, sun: &Sun, dice: &mut StdRng) -> Option<Vec3> {
    let r = between.planet.radius;
    let ahead = if m.vel.length() > 2.0 { flat(m.vel, m.dir) } else { m.gaze };
    let fits = |d: Vec3| {
        sun.is_night(d)
            && between.props.resolve(d, 0.0, 1.2, r).is_none()
            && marks.iter().all(|k| sphere::arc_dist(k.dir, d, r) > GNOME_SHY)
            && !views.iter().any(|v| gnome::in_picture(v, d, flat(m.dir - d, d), 1.9, between))
    };
    // (what lies in his way first)
    let far = |h: &Vec3| sphere::arc_dist(*h, m.dir, r);
    let mut near: Vec<Vec3> = haunts.iter().copied().filter(|h| (GNOME_WAITS.0..GNOME_WAITS.1).contains(&far(h)) && sun.is_night(*h)).collect();
    let weigh = |h: &Vec3| far(h) * (1.6 - flat(*h - m.dir, m.dir).dot(ahead));
    near.sort_by(|a, b| weigh(a).total_cmp(&weigh(b)));
    near.truncate(4);
    if !near.is_empty() && dice.gen_bool(0.65) {
        for _ in 0..8 {
            let h = near[dice.gen_range(0..near.len())];
            // rather behind it than in front
            let way = Quat::from_axis_angle(h, dice.gen_range(-1.8..1.8)) * flat(h - m.dir, h);
            let d = sphere::offset_dir(h, way, dice.gen_range(GNOME_BESIDE.0..GNOME_BESIDE.1), r);
            if fits(d) {
                return Some(d);
            }
        }
    }
    (0..8).find_map(|i| {
        let way = Quat::from_axis_angle(m.dir, dice.gen_range(-0.8..0.8)) * ahead;
        // (on a big world the edge is further off)
        let d = sphere::offset_dir(m.dir, way, dice.gen_range(GNOME_SPAWN_ARC.0..GNOME_SPAWN_ARC.1) + 1.5 * i as f32, r);
        fits(d).then_some(d)
    })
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
    haunts: Haunts,
    stones: Res<gnome::Stones>,
    mut crowd: Query<(&mut Enemy, Option<&mut gnome::Gnome>)>,
    mut s: ResMut<NightShift>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || left_out() {
        return;
    }
    let here = Some((run.run_seed, run.stage));
    if s.of != here {
        let mut dice = StdRng::seed_from_u64(run.run_seed ^ 0x0A17_E77E ^ (run.stage as u64) << 32);
        let party = dice.gen_range(30.0..80.0);
        *s = NightShift { of: here, dice, gnome: 5.0, herald: 14.0, party, dark: 0.0, nerve: GNOME_NERVE.0 };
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
    // (counting is only worth it when somebody is due)
    let count = |crowd: &Query<(&mut Enemy, Option<&mut gnome::Gnome>)>, kind: EnemyKind| crowd.iter().filter(|(e, _)| e.kind == kind).count() as u32;
    let turn_up = |kind: EnemyKind, band: (f32, f32), spread: f32, dice: &mut StdRng, commands: &mut Commands| -> bool {
        // somewhere in front of him, if there is room
        for _ in 0..6 {
            let way = Quat::from_axis_angle(m.dir, dice.gen_range(-spread..spread)) * m.gaze;
            let dir = sphere::offset_dir(m.dir, way, dice.gen_range(band.0..band.1), planet.radius);
            if props.resolve(dir, 0.0, 1.2, planet.radius).is_some() {
                continue;
            }
            enemies::spawn_enemy_at(commands, &assets, &planet, kind, dir, false, &sc, dice);
            return true;
        }
        false
    };
    if run.static_active || (home && mix >= NIGHT_FROM * 0.75) {
        s.herald -= dt;
        if s.herald <= 0.0 {
            s.herald = s.dice.gen_range(55.0..85.0);
            if count(&crowd, EnemyKind::StaticHerald) == 0 && turn_up(EnemyKind::StaticHerald, HERALD_SPAWN_ARC, 0.9, &mut s.dice, &mut commands) {
                told.after_dark[1] += 1;
            }
        }
    }
    let from = if home { NIGHT_FROM * 0.5 } else { NIGHT_FROM };
    if mix < from || run.static_active {
        return;
    }
    if !night {
        s.dark = (s.dark - 0.5 * dt).max(0.0);
        return;
    }
    s.dark += dt;
    told.dark += dt;
    s.nerve = (s.nerve - dt).max(0.0);
    s.party -= dt;
    if s.party <= 0.0 {
        s.party = if home { s.dice.gen_range(80.0..130.0) } else { s.dice.gen_range(180.0..300.0) };
        if count(&crowd, EnemyKind::GlowsporeHorror) == 0 && turn_up(EnemyKind::GlowsporeHorror, PINATA_SPAWN_ARC, 0.7, &mut s.dice, &mut commands) {
            told.after_dark[2] += 1;
        }
    }
    s.gnome -= dt;
    if s.gnome > 0.0 {
        return;
    }
    // One at first; then you look again. And one that everybody has left behind him is none that is
    // here: it goes round the other way, and there it is again.
    let most = (1 + (s.dark / 22.0) as u32).min(GNOME_CAP);
    let views = astro.views();
    let between = Between { planet: &planet, props: &props };
    let place = |dice: &mut StdRng| somewhere(&m, &marks, &haunts.all(&astro), &views, &between, &sun, dice);
    let lost = |e: &Enemy, g: &gnome::Gnome| {
        g.stone <= 0.0 && g.touch.is_none() && g.alone > GNOME_LEFT.1 && marks.iter().all(|k| sphere::arc_dist(k.dir, e.dir, planet.radius) > GNOME_LEFT.0)
    };
    let about = count(&crowd, EnemyKind::Tidewalker);
    if let Some((mut e, Some(mut g))) = crowd.iter_mut().find(|(e, g)| g.as_ref().is_some_and(|g| lost(e, g))) {
        s.gnome = s.dice.gen_range(3.0..6.0);
        if let Some(d) = place(&mut s.dice) {
            (e.dir, g.face) = (d, flat(m.dir - d, d));
            (g.met, g.gone, g.alone, g.near) = (default(), 0.0, 0.0, 0.0);
            // (somebody he has never seen before, with his hands folded)
            (g.known, g.pose) = (false, 0);
            told.again += 1;
        }
    } else if about < most && stones.list.len() < GNOME_STONES {
        s.gnome = s.dice.gen_range(10.0..18.0);
        if let Some(d) = place(&mut s.dice) {
            enemies::spawn_enemy_at(&mut commands, &assets, &planet, EnemyKind::Tidewalker, d, false, &sc, &mut s.dice);
            told.after_dark[0] += 1;
        }
    } else {
        s.gnome = 2.0;
    }
}
