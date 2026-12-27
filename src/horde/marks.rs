//! What somebody was hit with shows on him for a while. Lightning shows his bones, the way it
//! does in every cartoon there is; cold stays on him as frost, and he shivers under a cap of snow.
//!
//! His tag is full (`horde::Act`), so this is a change of clothes: two more materials, and the
//! same shader looks at `Look::mode.z` to see which it is. Every machine works this out for
//! itself, from the same blows it draws everything else from (`HitMsg`).

use super::*;
use crate::content::enemies::EnemyKind;
use crate::content::weapons::WeaponKind;
use crate::enemies::{Boss, Enemy, EnemyAssets};
use crate::messages::HitMsg;

/// How long his bones show, and how soon they can again: there are weapons that shock somebody
/// three times a second, and that is not a joke, it is a broken lamp. (He blinks twice in that
/// time, see `bones` in `horde.wgsl`: the two numbers together keep it under three a second.)
const STRUCK_SECS: f32 = 0.34;
const STRUCK_EVERY: f32 = 0.95;
/// Frost outlives the tick of the field that made it.
const COLD_SECS: f32 = 1.2;

/// What he was hit with, if it is something that shows.
fn mark_of(w: WeaponKind) -> Option<f32> {
    use WeaponKind::*;
    match w {
        Tesla | StormCore | StaticCling | FullDischarge => Some(1.0),
        CryoVent | AbsoluteZero => Some(2.0),
        _ => None,
    }
}

/// Until when he wears what, on the game's clock, and when lightning may show on him again.
#[derive(Default, Clone, Copy)]
pub struct Worn {
    struck: f32,
    again: f32,
    cold: f32,
}

pub fn marks(
    time: Res<Time>,
    assets: Res<EnemyAssets>,
    save: Res<crate::save::MetaSave>,
    mut hits: MessageReader<HitMsg>,
    mut worn: Local<HashMap<Entity, Worn>>,
    // (not a boss, nor what one is strung from, who is the size of a house and only winces; nor The
    // Static, which is a picture)
    mut bodies: Query<(&Enemy, &mut MeshMaterial3d<HordeMat>), (Without<Boss>, Without<crate::bosses::Part>)>,
) {
    let now = time.elapsed_secs();
    // bones are a flash, and whoever asked for fewer of those gets the plain flinch
    let calm = Taste::of(&save).calm;
    for hit in hits.read() {
        let Some(mark) = hit.weapon().and_then(mark_of) else { continue };
        if !bodies.contains(hit.target) {
            continue;
        }
        let w = worn.entry(hit.target).or_default();
        if mark > 1.5 {
            w.cold = now + COLD_SECS;
        } else if !calm && now >= w.again {
            (w.struck, w.again) = (now + STRUCK_SECS, now + STRUCK_EVERY);
        }
    }
    worn.retain(|id, w| {
        let Ok((e, mut mat)) = bodies.get_mut(*id) else { return false };
        if e.kind == EnemyKind::Ghost {
            return false;
        }
        let want = if now < w.struck {
            &assets.struck_mat
        } else if now < w.cold {
            &assets.cold_mat
        } else {
            &assets.mats[&e.kind]
        };
        if mat.0 != *want {
            mat.0 = want.clone();
        }
        now < w.struck.max(w.cold).max(w.again)
    });
}

/// What `marks` dresses them in.
pub fn struck_material() -> HordeMat {
    marked(1.0)
}

pub fn cold_material() -> HordeMat {
    marked(2.0)
}

fn marked(z: f32) -> HordeMat {
    let mut m = material();
    m.extension.look.mode.z = z;
    m
}
