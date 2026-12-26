//! SPLITSHROOM: a nesting doll in a space suit. Somebody opens it, and there is always a smaller one
//! inside: one, two, four, each quicker than the last and with a wider smile (which is painted by
//! its size: `horde.wgsl`, `doll_face`).

use super::*;

/// `EnemyVis::state`: on its feet, or on its way out of the one before (`alt` metres up).
pub const WALKS: u8 = 0;
pub const HOPS: u8 = 1;

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Shroom {
    /// 0: the whole one. 1: one of the two in it. 2: one of the four in those.
    pub size: u8,
    /// On its way out: for how long already, and which way.
    pub hop: Option<(f32, Vec3)>,
}

/// Its shell goes where everybody's goes (`orbit`), and the two in it hop out to either side.
pub fn comes_open(
    gone: On<Remove, Shroom>,
    q: Query<(&Enemy, &Shroom)>,
    mut commands: Commands,
    assets: Option<Res<EnemyAssets>>,
    planet: Option<Res<CurrentPlanet>>,
    mut fx: MessageWriter<NeighbourFxMsg>,
    mut told: ResMut<NeighbourTelemetry>,
) {
    let (Some(assets), Some(planet), Ok((e, s))) = (assets, planet, q.get(gone.entity)) else { return };
    // (a stage that ends takes them away whole)
    if e.hp > 0.0 {
        return;
    }
    told.opened[s.size.min(2) as usize] += 1;
    fx.write(say(NeighbourFx::Opened { dir: e.dir, size: s.size }));
    if s.size >= 2 {
        return;
    }
    let rng = &mut rand::thread_rng();
    let (was, i) = (s.size as usize, s.size as usize + 1);
    let out = anyhow(e.dir, rng);
    for way in [out, -out] {
        let id = enemies::spawn_enemy(&mut commands, &assets, &planet, EnemyKind::Splitshroom, e.dir, false, 1.0, 1.0, rng);
        let hp = e.max_hp * SHROOM_HP[i] / SHROOM_HP[was];
        commands.entity(id).insert((
            Enemy {
                kind: e.kind,
                dir: e.dir,
                hover: 0.0,
                speed: SHROOM_SPEED[i] * rng.gen_range(0.92..1.10),
                damage: e.damage * SHROOM_DAMAGE[i] / SHROOM_DAMAGE[was],
                xp: SHROOM_XP[i],
                hp,
                max_hp: hp,
                elite: false,
                // nobody is bitten by something he has not seen land
                contact_cd: SHROOM_HOP.0 + 0.3,
                slow: 0.0,
                knock: Vec3::ZERO,
                flash: 0.0,
                scale: SHROOM_SCALE[i] * rng.gen_range(0.95..1.05),
                wobble: rng.gen_range(0.0..TAU),
                stride: rng.gen_range(0.0..TAU),
            },
            Shroom { size: i as u8, hop: Some((0.0, way)) },
            EnemyVis { state: HOPS, alt: 0.0, heading: way },
            SelfSteered,
        ));
        told.hopped += 1;
    }
}

/// HOST: head over heels, and down on its feet. From then on it walks like everybody.
pub fn hop(
    mut commands: Commands,
    time: Res<Time>,
    planet: Res<CurrentPlanet>,
    props: Res<PropColliders>,
    mut q: Query<(Entity, &mut Enemy, &mut Shroom, &mut EnemyVis), With<SelfSteered>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (id, mut e, mut s, mut vis) in &mut q {
        let Some((age, way)) = s.hop else { continue };
        enemies::tick_enemy(&mut e, dt);
        let age = age + dt;
        let f = (age / SHROOM_HOP.0).min(1.0);
        let way = stroll(&mut e, way, SHROOM_HOP.1, &props, &planet, dt);
        *vis = EnemyVis { state: HOPS, alt: 4.0 * SHROOM_HOP.2 * f * (1.0 - f), heading: way };
        s.hop = Some((age, way));
        if f >= 1.0 {
            s.hop = None;
            *vis = EnemyVis { heading: way, ..default() };
            commands.entity(id).remove::<SelfSteered>();
        }
    }
}

pub fn self_check() -> Result<(), String> {
    // all seven together: no better a bargain than anybody else who walks up to you
    let whole = EnemyKind::Splitshroom.def();
    let (n, mut hp, mut xp) = ([1.0, 2.0, 4.0], 0.0, 0.0);
    for i in 0..3 {
        hp += n[i] * whole.hp * SHROOM_HP[i];
        xp += n[i] * SHROOM_XP[i];
    }
    let shambler = EnemyKind::Shambler.def();
    let (rate, usual) = (xp / hp, shambler.xp / shambler.hp);
    if rate > usual * 1.3 {
        return Err(format!("a whole Splitshroom pays {rate:.3} xp a hit point, a Shambler {usual:.3}"));
    }
    if SHROOM_XP[0] + SHROOM_XP[1] > 0.0 {
        return Err("the first two sizes of a Splitshroom pay twice".into());
    }
    Ok(())
}
