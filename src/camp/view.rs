//! WHERE THE LENS GOES at the camp, when he does something that wants looking at: over his shoulder
//! and slowly in to the television once he has sat down, and in front of a picture on the washing line
//! when he bends over it. It goes from where the chase camera is, and back to where that is by then:
//! nothing snaps (camera law, GDD §4).
//!
//! And how good the picture is; and what is said at the set, which is not said to him.

use super::house::{self, Does, Stand, Thing, Yard};
use super::{looks, smooth, Bent, Stirred};
use crate::input::{Act, Acts};
use crate::messages::{Sfx, SfxMsg};
use crate::player::{LocalPlayer, Player, PlayerRig};
use crate::save::MetaSave;
use crate::scenery::kit::turn_x;
use crate::turtle::{tube::Pane, Says, TankCam};
use bevy::prelude::*;

/// Seconds from the chase camera to over his shoulder, and from there in to the glass; and back.
const SETTLES: f32 = 1.5;
const GOES_IN: f32 = 4.2;
const RISES: f32 = 1.1;
/// ...to a picture on the line, and from one to the next.
const BENDS: f32 = 0.9;
/// How far off the glass, and off a picture, it ends (metres), and through how long a lens.
const NEAR_GLASS: f32 = 0.92;
const NEAR_CARD: f32 = 1.10;
const LONG: f32 = 46.0;

/// How far in it is, both ways of it (0..1, eased on the way out to the picture).
#[derive(Resource, Default)]
pub struct Lens {
    /// Seconds sat.
    pub sat: f32,
    /// How much of the way (over the shoulder, to the glass, to the line).
    pub over: f32,
    pub glass: f32,
    pub line: f32,
    /// Where it is on the line.
    card: Option<Transform>,
    /// Which seat it looked over the shoulder of, and from where.
    shoulder: Option<Transform>,
}

/// How good the picture is, by how much of a mast there is; the last of them could be a window.
const CLEAR: [f32; 6] = [0.13, 0.44, 0.62, 0.74, 0.84, 0.94];

pub fn reception(pieces: usize, since_the_knock: f32) -> f32 {
    let k = CLEAR[pieces.min(5)];
    // (a knock helps. It always has)
    let helped = (1.0 - smooth((since_the_knock - 2.5) / 5.0)) * smooth(since_the_knock / 0.6);
    k + (0.96 - k) * 0.42 * helped
}

/// The glass of the set shows what the mast lets through, and there is somebody in it while anybody
/// is about.
pub fn tune(yards: Query<&Yard>, stirred: Res<Stirred>, me: Query<&Player, With<LocalPlayer>>, mut panes: Query<&mut Pane>) {
    let clear = reception(yards.iter().next().map_or(0, |y| y.house.pieces()), stirred.mast);
    let fine = me.single().is_ok_and(super::watches);
    for mut p in &mut panes {
        let want = Pane { clear, fine, near: true };
        if (p.clear - want.clear).abs() > 0.002 || p.fine != want.fine || p.near != want.near {
            *p = want;
        }
    }
}

fn eases(k: &mut f32, to: bool, dt: f32, up: f32, down: f32) {
    *k = if to { (*k + dt / up).min(1.0) } else { (*k - dt / down).max(0.0) };
}

fn between(a: Transform, b: Transform, k: f32) -> Transform {
    Transform { translation: a.translation.lerp(b.translation, k), rotation: a.rotation.slerp(b.rotation, k), scale: a.scale }
}

#[allow(clippy::type_complexity)]
pub fn lean_in(
    time: Res<Time<Real>>,
    mut lens: ResMut<Lens>,
    bent: Res<Bent>,
    me: Query<&Player, With<LocalPlayer>>,
    planet: Res<crate::planet::CurrentPlanet>,
    stands: Query<&Stand>,
    mut cam: Query<(&mut Transform, &mut Projection), With<PlayerRig>>,
) {
    let (Ok(p), Ok((mut cam, mut proj))) = (me.single(), cam.single_mut()) else { return };
    let dt = time.delta_secs().min(0.1);
    let sat = super::watches(p);
    lens.sat = if sat { lens.sat + dt } else { 0.0 };
    eases(&mut lens.over, sat, dt, SETTLES, RISES);
    let there = lens.sat > SETTLES * 0.75;
    eases(&mut lens.glass, sat && there, dt, GOES_IN, RISES);
    eases(&mut lens.line, bent.0.is_some(), dt, BENDS, BENDS * 0.8);
    let find = |what: Thing| stands.iter().find(|s| s.what == what).map(|s| s.home);
    if lens.over > 0.0 {
        let Some(set) = find(Thing::Set) else { return };
        let up = p.dir;
        let seat = planet.surface_point(p.dir);
        let glass = set.transform_point(looks::PICTURE);
        if sat || lens.shoulder.is_none() {
            // behind him, a little higher than his head, and to that side of it where nobody sits
            let to = (glass - seat - up * (glass - seat).dot(up)).normalize_or(p.facing);
            let right = to.cross(up);
            let eye = seat + up * 1.62 - to * 1.75 - right * 0.62;
            lens.shoulder = Some(Transform::from_translation(eye).looking_at(glass.lerp(seat + up * 0.9, 0.18), up));
        }
        let face = set.rotation * turn_x(looks::LEANS) * Vec3::Z;
        let near = Transform::from_translation(glass + face * NEAR_GLASS).looking_at(glass, set.rotation * Vec3::Y);
        let over = lens.shoulder.unwrap_or(near);
        let k = smooth(lens.glass);
        *cam = between(between(*cam, over, smooth(lens.over)), near, k * smooth(lens.over));
        long_lens(&mut proj, k);
    } else {
        lens.shoulder = None;
    }
    if lens.line > 0.0 {
        let nth = bent.0.and_then(|n| find(Thing::Card(n)));
        if let Some(card) = nth {
            let mid = card.transform_point(Vec3::Y * -house::CARD.y * 0.52);
            let want = Transform::from_translation(mid + card.rotation * Vec3::Z * NEAR_CARD).looking_at(mid, card.rotation * Vec3::Y);
            let k = 1.0 - (-dt * 7.5).exp();
            lens.card = Some(lens.card.map_or(want, |was| between(was, want, k)));
        }
        if let Some(at) = lens.card {
            let k = smooth(lens.line);
            *cam = between(*cam, at, k);
            long_lens(&mut proj, k);
        }
    } else {
        lens.card = None;
    }
}

/// The lamp on his helmet, for whoever holds his nose to a picture that hangs in the shade.
#[derive(Component)]
pub struct Lamp;

/// How much light it gives a picture (lux), and where it is from the lens, metres.
const LIT: f32 = 2_600.0;
const FROM_THE_LENS: Vec3 = Vec3::new(0.30, 0.42, 0.10);

pub fn light_it(mut commands: Commands, lens: Res<Lens>, cam: Query<&Transform, (With<PlayerRig>, Without<Lamp>)>, mut lamp: Query<(Entity, &mut PointLight, &mut Transform), With<Lamp>>) {
    let Ok(cam) = cam.single() else { return };
    let (at, k) = (Transform::from_translation(cam.transform_point(FROM_THE_LENS)), smooth(lens.line));
    let lumens = k * crate::sets::lumens(LIT, NEAR_CARD);
    match lamp.iter_mut().next() {
        Some((e, ..)) if lens.line <= 0.0 => commands.entity(e).despawn(),
        Some((_, mut light, mut tf)) => (light.intensity, *tf) = (lumens, at),
        None if lens.line > 0.0 => {
            commands.spawn((Lamp, PointLight { color: Color::srgb(1.0, 0.95, 0.84), intensity: lumens, range: 5.0, shadows_enabled: false, ..default() }, at, crate::planet::StageScoped));
        }
        None => {}
    }
}

/// A longer lens, for something flat.
fn long_lens(proj: &mut Projection, k: f32) {
    if let Projection::Perspective(pp) = proj {
        pp.fov += (LONG.to_radians() - pp.fov) * k;
    }
}

/// How long the paper at the foot of the glass tells him what else he can do, once he sits.
const TELLS: f32 = 7.0;

/// What there is to do with the hands while he sits, or looks at pictures: what the paper says.
pub fn meanwhile(p: &Player, bent: Option<usize>, pictures: usize, lens: Option<&Lens>) -> Option<String> {
    if let Some(nth) = bent {
        return Some(if pictures > 1 { format!("[left] [right] {} of {pictures}", nth + 1) } else { "[back] Hang it back up".into() });
    }
    (super::watches(p) && lens.is_some_and(|l| (2.2..2.2 + TELLS).contains(&l.sat))).then(|| "[use] Tap on the glass".into())
}

/// He sits, and there is one thing his hands do. (Every other thing gets him up.)
pub fn tap(acts: Res<Acts>, lens: Res<Lens>, mut cam: ResMut<TankCam>, mut sfx: MessageWriter<SfxMsg>) {
    if lens.sat > 0.8 && acts.just(Act::Use) {
        cam.tap();
        sfx.write(SfxMsg(Sfx::Tank));
    }
}

/// What is said at the set, once each: there is somebody new to talk to; and what stands on the mast
/// since he was here last.
pub fn chatter(mut says: MessageWriter<Says>, lens: Res<Lens>, mut save: ResMut<MetaSave>, me: Query<Entity, With<LocalPlayer>>, time: Res<Time<Real>>, mut here: Local<(Option<Entity>, f32)>) {
    let who = me.single().ok();
    if here.0 != who {
        *here = (who, 0.0);
    }
    here.1 += time.delta_secs().min(0.1);
    let mine = super::mast::count(crate::worn::Parts::earned(&save.counters)) as u32;
    if save.camp.mast < mine && here.1 > 4.0 {
        save.camp.mast = mine;
        says.write(Says("camp_mast"));
        save.save();
    } else if !save.camp.sat && lens.sat > 2.4 {
        save.camp.sat = true;
        says.write(Says("camp_telly"));
        save.save();
    }
}

/// The glass is new, or there is a Yard and nobody has told it how it is lit.
pub fn glaze(mut commands: Commands, new: Query<(Entity, &Does), (Added<Does>, Without<Pane>)>, yards: Query<&Yard>) {
    let pieces = yards.iter().next().map_or(0, |y| y.house.pieces());
    for (e, does) in &new {
        if *does == Does::Glass {
            commands.entity(e).insert(Pane { clear: reception(pieces, 99.0), fine: false, near: true });
        }
    }
}
