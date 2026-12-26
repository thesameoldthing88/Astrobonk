//! What every body is doing right now: worked out on each machine for itself, and written into
//! its tag. Acting is mostly saying what is about to happen, so most of this is anticipation:
//! the rear before the bite, the glow before the shot, the eyes that are already on you while
//! the body is still coming round.

use super::*;
use crate::affixes::Affixes;
use crate::bestiary::{EnemyVis, PoseMemo};
use crate::bosses::{CraterpillarSegment, Fight, Role, Step};
use crate::config::*;
use crate::enemies::{AnubotBeam, Beamer, Boss, Buried, EnemyAssets, EnemyProjectile, Lobber, MortarShell, Spitter, Stunned, BLINK, MORTAR, SPIT, ZAP};
use crate::netenemy::{NetEnemy, NetId};
use crate::planet::CurrentPlanet;
use crate::player::Player;
use crate::remote::RemoteAstronaut;
use crate::sphere;
use bevy::light::NotShadowCaster;
use std::f32::consts::TAU;

/// The snap of a bite starts here in `Act::bite` (what comes before it is the rearing back).
const SNAP: f32 = 0.36;
const SNAP_SECS: f32 = 0.34;
/// How long before a shot the body says so.
const SPIT_LEAD: f32 = 0.75;
const MORTAR_LEAD: f32 = 1.0;
/// The Judge goes down to look at whoever has come before him: all the way within so many metres,
/// and from so many on only as far as he stoops anyway (`STOOP`).
const BENCH: (f32, f32) = (9.0, 20.0);
pub(super) const STOOP: f32 = 0.45;
/// Within the second of these he straightens up again, down to that share of it when they all but
/// touch: his head would be between Milo and the camera.
const TOO_CLOSE: (f32, f32, f32) = (2.5, 4.5, 0.62);
/// He gets up quickly, and takes his time going down.
const RISES: (f32, f32) = (7.0, 2.6);

/// A blow whitens a body for this long, and not again for that long after it began: what bounces
/// about in a crowd hits everybody in it five times a second, and it was a crowd of statues. The
/// blows between make it flinch, and the sparks are there every time.
const FLASH: (f32, f32) = (0.11, 0.34);
/// Something the size of a house only pales, and more briefly: under four weapons nobody would ever
/// see what colour he is.
const BIG_FLASH: (f32, f32) = (0.07, 0.34);
/// Neither comes three times a second, whatever is hitting him: he may stand two thirds of the
/// picture high, and that is what no picture may do to somebody who cannot bear it, and has not
/// been to the settings yet.
const _: () = assert!(FLASH.1 * 3.0 > 1.0 && BIG_FLASH.1 * 3.0 > 1.0);
/// And anybody at all for this long, for somebody who has to have few flashes and short.
const CALM_FLASH_SECS: f32 = 0.10;

/// What a body has in mind that its other components do not say.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(MeshTag)]
pub struct Acting {
    /// Seen before: the first look at a body is not a movement.
    met: bool,
    stride: f32,
    /// The tag's steps of `go` and `turn` as last written (`settle`), and the turn itself, eased.
    go: f32,
    turn: f32,
    look: f32,
    /// The snap of a bite or a shot running out; 0 = none.
    snap: f32,
    heat: f32,
    /// Its weapon's cooldown when last seen. A joiner is not told: it hears the shot
    /// (`overhear`) and counts for itself.
    cd: f32,
    /// The same for its teeth.
    teeth: f32,
    /// When its last flash began, where flashes are rationed.
    flash_at: f32,
    /// Which blow of a boss's has been seen to land (`Fight::stamp`).
    struck: Option<(u8, u8, u8, u8)>,
    /// Under the ground when last seen.
    under: bool,
    /// How far over his bench a judge is leaning.
    bow: f32,
    /// Its `EdgeLight`, while it wears one.
    edge: Option<Entity>,
}

/// `x` in steps of `1/n`, but only once it has clearly left the step it was on: a value that
/// sits between two would flicker.
fn settle(was: f32, x: f32, n: f32) -> f32 {
    if (x - was).abs() * n > 0.7 { (x * n).round() / n } else { was }
}

/// Which individual this is. Its wire id where it has one, so host and joiner draw the same
/// body; its entity in a solo game.
fn who(e: Entity, id: Option<&NetId>) -> u32 {
    let x = id.map_or(e.to_bits() as u32 ^ (e.to_bits() >> 32) as u32, |n| n.0 as u32 | 0x10_0000);
    x.wrapping_add(1).wrapping_mul(0x9E37_79B9) >> 20 & 127
}

/// Turn a body toward `want` (any direction; its part along the ground counts), the heavier the
/// slower. Kept in the rotation itself, so whoever places a body need not remember a facing.
pub fn come_round(was: Quat, up: Vec3, want: Vec3, scale: f32, dt: f32) -> Quat {
    let flat = |v: Vec3| (v - up * v.dot(up)).try_normalize();
    let Some(want) = flat(want) else { return sphere::frame_quat(up, was * Vec3::NEG_Z) };
    // a body nobody has turned yet has no side to come round from
    let Some(now) = flat(was * Vec3::NEG_Z).filter(|_| was != Quat::IDENTITY) else { return sphere::frame_quat(up, want) };
    let off = now.cross(want).dot(up).atan2(now.dot(want));
    let k = 1.0 - (-9.0 / scale.max(0.6) * dt).exp();
    sphere::frame_quat(up, Quat::from_axis_angle(up, off * k) * now)
}

/// What somebody says for himself who says something (`Act::word`), when nobody asks: on a contact
/// sheet, or a body with nothing behind it yet.
pub(super) fn at_rest(b: Body, act: Act) -> Act {
    let Body::Crowd(kind) = b else { return act };
    let word = match kind {
        EnemyKind::ChorusNode => 9,
        // (a third full)
        EnemyKind::Graviton => 42,
        // hands folded, not a stone in him
        EnemyKind::Tidewalker => 0,
        _ => return act,
    };
    // (somebody who never takes a step keeps his seed where his steps would be)
    let phase = if kind == EnemyKind::Graviton { act.phase } else { act.seed as f32 / 128.0 };
    Act { word: act.word.or(Some(word)), phase, aura: 0, ..act }
}

/// Every machine, every frame, last of all: what each body is doing, into its tag.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn act(
    mut commands: Commands,
    (time, real): (Res<Time>, Res<Time<Real>>),
    (save, mut gate): (Res<crate::save::MetaSave>, ResMut<crate::fx::FlashGate>),
    (planet, assets, hush, sky): (Option<Res<CurrentPlanet>>, Option<Res<EnemyAssets>>, Res<crate::bosses::Hush>, Res<crate::events::Event>),
    here: Query<(&Player, &Transform), Without<Enemy>>,
    there: Query<&RemoteAstronaut>,
    mut q: Query<
        (
            Entity,
            &Enemy,
            &mut Transform,
            &mut Acting,
            &mut MeshTag,
            (Option<&NetId>, Has<NetEnemy>, Option<&Affixes>, Has<Stunned>, Has<Buried>, Has<crate::bosses::Watches>),
            (Option<&EnemyVis>, Option<&PoseMemo>),
            (Option<&Beamer>, Option<&Spitter>, Option<&Lobber>),
            (Option<(&Boss, &Fight)>, Option<&AnubotBeam>),
        ),
        Without<CraterpillarSegment>,
    >,
    mut beads: Query<(&CraterpillarSegment, &crate::bosses::Part, &Enemy, &mut MeshTag)>,
    mut edges: Query<&mut MeshTag, (With<EdgeLight>, Without<Enemy>, Without<CraterpillarSegment>)>,
) {
    let (Some(planet), Some(assets)) = (planet, assets) else { return };
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let photo = save.accessibility.photosensitive;
    let now = real.elapsed_secs();
    // this frame's one question to the screen's flash budget, asked by whoever is hit first
    let mut may_flash: Option<bool> = None;
    let mut marks: Vec<(Vec3, Vec3)> = here.iter().map(|(p, tf)| (p.dir, tf.translation)).collect();
    marks.extend(there.iter().map(|r| (r.dir, planet.surface_point(r.dir) + r.dir * 0.6)));
    let mut heads: HashMap<Entity, Act> = HashMap::new();

    for (id, e, mut tf, mut a, mut tag, (net, proxy, affixes, stunned, buried, watches), (vis, memo), (beamer, spitter, lobber), (boss, beam)) in &mut q {
        let up = e.dir;
        let mark = marks.iter().max_by(|x, y| x.0.dot(up).total_cmp(&y.0.dot(up)));
        let state = vis.map_or(0, |v| v.state);
        let mut act = Act { seed: who(id, net), aura: aura_of(e, affixes), ..default() };
        if boss.is_some() {
            act.aura = 0;
        }

        // ---- the legs: how far they have carried it since the last look
        if !a.met {
            a.stride = e.stride;
        }
        let walked = (e.stride - a.stride).rem_euclid(TAU) / STRIDE_RATE;
        a.stride = e.stride;
        a.go = settle(a.go, (walked / dt / 6.0).clamp(0.0, 1.4), 5.0);
        (act.phase, act.go) = ((e.stride + e.wobble) / TAU, a.go);
        if let Some(m) = memo {
            match e.kind {
                EnemyKind::Rollo => (act.phase, act.go) = (m.spin / TAU, 0.8),
                EnemyKind::Mimic => (act.phase, act.go) = (m.spin / TAU, 1.2),
                EnemyKind::Sunskimmer => act.go = 0.8,
                // under the ground there is nothing to walk on
                EnemyKind::Trencher if state != EnemyVis::SURFACED => act.go = 0.0,
                _ => {}
            }
        }

        // (the new neighbours have a word to say for themselves, and some of them never take a step)
        let says = crate::neighbours::look::says(e.kind, vis, memo);
        if let Some(s) = &says {
            (act.word, act.aura) = (s.word, 0);
            if s.still {
                (act.phase, act.go) = (act.seed as f32 / 128.0, 0.0);
            }
            if s.dizzy && !hush.0 {
                act.fate = Fate::Stunned;
            }
        }

        // ---- the eyes: how far round its mark still is
        let mut gap = f32::MAX;
        let mut arc = f32::MAX;
        if let Some((dir, pos)) = mark {
            let face = tf.rotation * Vec3::NEG_Z;
            let to = pos - tf.translation;
            let to = to - up * to.dot(up);
            // right on top of it there is no telling left from right
            let sure = (to.length() / 0.8).min(1.0);
            let off = face.cross(to).dot(up).atan2(face.dot(to)) * sure;
            // (a judge looks down his own light, and nowhere else)
            let want = if beam.is_some_and(|b| b.state > 0) { 0.0 } else { (off / 1.1).clamp(-1.0, 1.0) };
            a.look = if a.met { a.look + (want - a.look) * (1.0 - (-11.0 * dt).exp()) } else { want };
            gap = tf.translation.distance(*pos) - (e.scale * 0.55 + PLAYER_RADIUS + 0.25);
            arc = sphere::arc_dist(up, *dir, planet.radius);
        }
        a.turn = settle(a.turn, a.look, 7.0);
        act.turn = a.turn;

        // ---- the shot: every weapon glows before it goes off, and kicks when it does
        let lead = |cd: f32, secs: f32, range: f32| if arc < range && cd < secs { 1.0 - cd.max(0.0) / secs } else { 0.0 };
        let mut fired = false;
        let cooldown = |a: &mut Acting, fired: &mut bool, known: Option<f32>, lead_secs: f32, range: f32| {
            match known {
                Some(cd) => {
                    *fired |= a.met && cd > a.cd + 0.5;
                    a.cd = cd;
                }
                // heard it fire: counting
                None => a.cd = (a.cd - dt).max(0.0),
            }
            if a.cd > 0.0 || known.is_some() { lead(a.cd, lead_secs, range) } else { 0.0 }
        };
        let heat = match e.kind {
            EnemyKind::Beamer | EnemyKind::BeamerPrime => {
                let secs = if e.kind == EnemyKind::Beamer { BEAMER_CHARGE_SECS } else { PRIME_CHARGE_SECS };
                let charging = beamer.map_or(0.0, |b| b.charging);
                fired = charging <= 0.0 && a.heat > 0.8;
                if charging > 0.0 { (1.0 - charging / secs).max(0.05) } else { 0.0 }
            }
            EnemyKind::Spitter => cooldown(&mut a, &mut fired, spitter.map(|s| s.cd), SPIT_LEAD, SPIT.0),
            EnemyKind::Ufo => cooldown(&mut a, &mut fired, spitter.map(|s| s.cd), SPIT_LEAD, ZAP.0),
            EnemyKind::Lobber => cooldown(&mut a, &mut fired, lobber.map(|l| l.cd), MORTAR_LEAD, MORTAR.0),
            EnemyKind::Trencher if state == EnemyVis::WINDUP => memo.map_or(0.0, |m| 0.2 + 0.8 * m.age / TRENCH_WINDUP_SECS),
            EnemyKind::Sunskimmer if state == EnemyVis::DIVE => vis.map_or(0.0, |v| 0.35 + 0.65 * (1.0 - v.alt / SKIM_ALTITUDE)),
            EnemyKind::ChorusNode => {
                // one more message
                fired = a.met && a.cd != state as f32;
                a.cd = state as f32;
                says.as_ref().map_or(0.0, |s| s.heat)
            }
            EnemyKind::OrbiterWisp => {
                fired = a.heat > 0.8 && state != crate::neighbours::wisp::AIMS;
                says.as_ref().map_or(0.0, |s| s.heat)
            }
            _ => says.as_ref().map_or(0.0, |s| s.heat),
        };
        let mut heat = heat.clamp(0.0, 1.0);
        if let Some(b) = boss {
            // how far it has wound itself up is its fight's to say, on every machine alike; and
            // when a warning is over, that was the blow
            let (b, f) = b;
            heat = crate::bosses::wound(b.kind, f);
            if f.step == Step::Strike && a.struck != Some(f.stamp()) {
                fired = a.met && a.heat > 0.3 && heat <= 0.0;
                a.struck = Some(f.stamp());
            }
        }
        // rising is a wind-up; falling is letting go, all at once
        a.heat = if heat > a.heat { (a.heat + 3.5 * dt).min(heat) } else { heat };
        if let Some(beam) = beam {
            // he bends to his light before it comes on, and stays there; for the gavel he gets up,
            // and comes down with it; and with the sentence at his back he stands up straight
            let sentenced = boss.is_some_and(|(b, f)| f.does(b.kind) == crate::bosses::Does::Sentence);
            let want = if sentenced {
                0.0
            } else if beam.state > 0 {
                bosses::LAMP_BOW
            } else if a.heat > 0.0 || stunned {
                0.35
            } else {
                let far = ((arc - BENCH.0) / (BENCH.1 - BENCH.0)).clamp(0.0, 1.0);
                let room = ((arc - TOO_CLOSE.0) / (TOO_CLOSE.1 - TOO_CLOSE.0)).clamp(0.0, 1.0);
                (1.0 - (1.0 - STOOP) * far) * (TOO_CLOSE.2 + (1.0 - TOO_CLOSE.2) * room)
            };
            let rate = if want < a.bow { RISES.0 } else { RISES.1 };
            a.bow = if a.met { a.bow + (want - a.bow) * (1.0 - (-rate * dt).exp()) } else { want };
            (act.seed, act.bow) = (0, a.bow);
        }

        // ---- the bite
        // (some of the new neighbours would never: nobody is near enough for them)
        let bites = says.as_ref().is_none_or(|s| s.bites);
        let gap = if bites { gap } else { f32::MAX };
        let mut teeth = if bites { e.contact_cd } else { 0.0 };
        if proxy {
            // nobody streams a joiner the bites of a crowd: close enough is close enough
            teeth = (a.teeth - dt).max(0.0);
            if teeth <= 0.0 && gap < 0.0 && !stunned {
                teeth = CONTACT_TICK;
            }
        }
        fired |= a.met && teeth > a.teeth + 0.2;
        a.teeth = teeth;
        // what comes up out of the ground comes up snapping
        fired |= a.under && !buried;
        a.under = buried;
        if fired {
            a.snap = SNAP;
        } else if a.snap > 0.0 {
            a.snap += dt * (1.0 - SNAP) / SNAP_SECS;
            if a.snap >= 1.0 {
                a.snap = 0.0;
            }
        }
        act.bite = if a.snap > 0.0 {
            a.snap
        } else if teeth > 0.0 {
            // chewing: back again for the next one
            0.32 * (1.0 - teeth / (CONTACT_TICK - SNAP_SECS)).clamp(0.0, 1.0)
        } else if boss.is_some_and(|(b, f)| !crate::bosses::bites(b.kind, f)) {
            0.0
        } else {
            0.32 * (1.0 - gap / 1.4).clamp(0.0, 1.0)
        };
        act.heat = if a.snap > 0.0 { 0.0 } else { a.heat };
        if let (EnemyKind::Trencher, EnemyVis::ERUPT, Some(m)) = (e.kind, state, memo) {
            // the uppercut: claws high all the way up, then down
            act.bite = 0.30 + 0.70 * ((m.age / TRENCH_ERUPT_SECS - 0.45) / 0.55).clamp(0.0, 1.0);
        }
        if buried && boss.is_none() && e.kind != EnemyKind::Trencher {
            // (on his way up out of the ground, his hands go first: `neighbours::climb`)
            act.bite = 0.30;
        }

        // ---- the hit: white for a blow, a flinch for the tick of a field or a beam. Rationed for
        // everybody, and for a photosensitive viewer his whole screen has one budget
        // (`fx::FlashGate`): a crowd that is hit as one would flash as one.
        let blow = e.flash > BLINK;
        let (secs, every) = match (boss.is_some(), photo) {
            (_, true) => (CALM_FLASH_SECS, PHOTO_MIN_FLASH_INTERVAL),
            (true, _) => BIG_FLASH,
            _ => FLASH,
        };
        if blow && now - a.flash_at >= every && (!photo || *may_flash.get_or_insert_with(|| gate.allow(time.elapsed_secs()))) {
            a.flash_at = now;
        }
        let since = now - a.flash_at;
        act.hit = match () {
            _ if a.flash_at <= 0.0 || since >= secs => (e.flash > 0.0) as u32,
            // (a body in the crowd fades over the second half of it)
            _ if boss.is_none() && !photo && since > secs * 0.5 => 2,
            _ => 3,
        };

        // (whoever watches television is anything but, and so is whoever sees somebody wait, or the sun
        // go out: the big ones, who turn last, were dizzy first. And of a garden gnome nobody has ever
        // seen anything move)
        let held = watches || hush.0 || sky.spellbound();
        if stunned && !held && e.kind != EnemyKind::Tidewalker || (e.kind == EnemyKind::Rollo && state == EnemyVis::STUNNED) {
            act.fate = Fate::Stunned;
        }
        a.met = true;
        // (whoever is put together out of pieces is posed by the one who does that, and has no
        // use for what a scale leaves over: `bosses::rig`)
        let rigged = boss.is_some_and(|(b, _)| crate::bosses::rig::has(b.kind));
        if rigged {
            act.seed = 0;
        }
        let new = act.tag();
        tf.scale = if rigged { Vec3::splat(tf.scale.y) } else { act.scale(tf.scale.y, a.look) };
        if let (Some(mut t), true) = (a.edge.and_then(|x| edges.get_mut(x).ok()), act.aura > 0) {
            t.set_if_neq(new.clone());
        } else if let Some(x) = a.edge.take() {
            commands.entity(x).try_despawn();
        } else if let (true, Some(shape)) = (act.aura > 0, assets.edge_meshes.get(&e.kind)) {
            let light = (EdgeLight, Mesh3d(shape.clone()), MeshMaterial3d(assets.edge_mat.clone()), new.clone(), NotShadowCaster);
            a.edge = Some(commands.spawn((light, ChildOf(id))).id());
        }
        tag.set_if_neq(new);
        if boss.is_some() {
            heads.insert(id, act);
        }
    }

    // the Craterpillar's beads walk on their head's legs, each a step behind the one before
    for (seg, part, e, mut tag) in &mut beads {
        let Some(head) = heads.get(&seg.head) else { continue };
        let mut own = Act { phase: head.phase - 0.13 * (seg.idx + 1) as f32, seed: seg.idx as u32 * 5 + 3, bite: 0.0, turn: 0.0, ..*head };
        if part.role == Role::Choir {
            // on his own he hops, and opens his mouth for his one note as he comes down on it
            own = Act { seed: own.seed, bite: crate::bosses::sings(part), hit: (e.flash * 3.0).ceil().clamp(0.0, 3.0) as u32, ..default() };
        }
        tag.set_if_neq(own.tag());
    }
}

/// A JOINER: whose shot was that? The wire says a shot is flying and from where; the body
/// standing there is the one that fired it, so its cooldown is known from here on.
#[allow(clippy::type_complexity)]
pub fn overhear(
    shots: Query<&EnemyProjectile, Added<EnemyProjectile>>,
    shells: Query<&MortarShell, Added<MortarShell>>,
    mut q: Query<(&Enemy, &mut Acting), With<NetEnemy>>,
) {
    let heard = shots
        .iter()
        .filter_map(|p| [(EnemyKind::Spitter, SPIT), (EnemyKind::Ufo, ZAP)].into_iter().find(|(_, w)| (w.2 - p.speed).abs() < 0.1).map(|(k, w)| (p.dir, k, w.1)))
        .chain(shells.iter().map(|s| (s.from, EnemyKind::Lobber, MORTAR.1)));
    for (from, kind, cooldown) in heard {
        let nearest = q.iter_mut().filter(|(e, _)| e.kind == kind).max_by(|a, b| a.0.dir.dot(from).total_cmp(&b.0.dir.dot(from)));
        if let Some((e, mut a)) = nearest {
            // (a tenth of a radian is several metres on any world: it left its muzzle a moment ago)
            if e.dir.dot(from) > 0.995 {
                (a.cd, a.snap, a.heat) = (cooldown, SNAP, 0.0);
            }
        }
    }
}
