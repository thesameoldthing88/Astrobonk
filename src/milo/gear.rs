//! WHAT HE HAS BROUGHT BACK, on him: five parts off the five who waited (`docs/ACT_THREE.md` §4), each as it
//! came off its owner, polished, or gold; and on the shell, by his own hand, where he has been. What the
//! parts DO is in `parts`.
//!
//! **How they hang.** Every piece is a mesh of its own and a child of the part of him it is fixed to (his
//! body, his head, a hand, a boot), so it goes wherever that goes, in every pose there is and in those that
//! somebody else strikes for him (`title`); the meshes of the suit itself know nothing of it, and their key
//! (`milo::look_key`) does not either. What moves by itself, moves in [`act`]: the feeler on its spring, the
//! gavels when they have had their say, the light in the lamp. That needs to be told three things about
//! whoever wears it ([`sense`]), and they are there on every machine for everybody it draws.
//!
//! **Room for a hat.** The crown of every helmet is left alone. The feeler stands behind it and to the
//! right, where there is no aerial, and leans away from whatever he will have up there.
//!
//! **The map.** Six plates round one: clockwise from the top the Moon, Mars, Pebble, Brrrr-9, the Dark Moon
//! and home; and when all six are painted, whom the shell was meant to be all along.

use super::{key, shared, Beam, Milo, MiloPart, Parts as Rig, DOME_UP, SHELL_AT, SHELL_R, SOLE};
use crate::content::characters::{Helmet, SuitLook, TURTLE_SKIN};
use crate::content::journey::Part;
use crate::content::planets::PlanetKind;
use crate::items::{DeathSave, ItemFx, ItemFxMsg};
use crate::meshkit::{at, mix, tone, MeshData};
use crate::messages::{NumKind, NumberMsg, Sfx, SfxAt};
use crate::net::{PlayerVitals, VITALS_LAMP_OUT, VITALS_OVERRULED};
use crate::parts;
use crate::player::{Player, PlayerId};
use crate::run::PlayerState;
use crate::suits::{CREAM, DOME, GOLD, STEEL};
use crate::worn::{Shine, Worn};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color::srgb(r, g, b)
}
/// The plaster he puts on everything that is broken.
const PLASTER: Color = rgb(1.0, 0.80, 0.70);
/// The grey tape he puts on everything else.
const TAPE: Color = rgb(0.58, 0.60, 0.66);
/// What is dark on gold.
const UMBER: Color = rgb(0.52, 0.28, 0.08);
/// Gold that knows it: a little redder in the shade than `suits::GOLD`, and it takes a highlight.
const REAL_GOLD: Color = rgb(1.0, 0.74, 0.20);

/// A thing of this colour in its three states of repair.
fn worked(s: Shine, own: Color) -> Color {
    match s {
        Shine::Scuffed => mix(tone(own, 0.66), rgb(0.40, 0.38, 0.40), 0.38),
        Shine::Clean => own,
        Shine::Gold => REAL_GOLD,
    }
}

/// +Y turned to `out`.
fn along(p: Vec3, out: Vec3) -> Transform {
    at(p).with_rotation(Quat::from_rotation_arc(Vec3::Y, out.normalize_or(Vec3::Y)))
}

// ------------------------------------------------------------------ the feeler

/// Its three lengths, from the helmet out: each turns on the end of the one before.
const STALK: [f32; 3] = [0.215, 0.195, 0.150];
const THICK: [f32; 4] = [0.030, 0.025, 0.019, 0.013];
/// How far a hair goes that is that long.
const REACH: f32 = STALK[0] + STALK[1] + STALK[2];

/// Where it stands on each helmet: a point on it, from the middle of the dome. (Which way out of it is the
/// way from there.)
fn root_of(helmet: Helmet) -> Vec3 {
    let on = |r: f32, back: f32, side: f32| {
        let (b, s) = (back.to_radians(), side.to_radians());
        Vec3::new(s.sin() * b.cos(), s.cos() * b.cos(), b.sin()) * r
    };
    match helmet {
        Helmet::Probe => Vec3::new(0.205, 0.352, 0.185),
        Helmet::HardHat | Helmet::Combat => on(DOME + 0.055, 24.0, 30.0),
        Helmet::Diver => on(DOME + 0.02, 34.0, 34.0),
        Helmet::Crown | Helmet::Halo => on(DOME, 36.0, 34.0),
        _ => on(DOME, 26.0, 28.0),
    }
}

fn stalk(i: usize, s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let (skin, band) = match s {
        Shine::Scuffed => (rgb(0.36, 0.35, 0.44), rgb(0.23, 0.22, 0.30)),
        Shine::Clean => (rgb(0.25, 0.28, 0.50), CREAM),
        Shine::Gold => (REAL_GOLD, UMBER),
    };
    let (a, b, l) = (THICK[i], THICK[i + 1], STALK[i]);
    if i == 0 {
        // what it is screwed on by, a good way into the helmet
        m.add_lathe(&[(0.078, -0.070), (0.080, -0.012), (0.064, 0.012), (0.046, 0.030), (0.0, 0.034)], 16, Transform::IDENTITY, worked(s, STEEL));
        for k in 0..3 {
            m.add_torus(0.034 - 0.002 * k as f32, 0.011, 12, 6, at(Vec3::Y * (0.034 + 0.017 * k as f32)), worked(s, STEEL));
        }
    }
    m.add_lathe(&[(a * 0.9, -0.010), (a, 0.02), (b, l)], 10, Transform::IDENTITY, skin);
    // a knuckle where it bends, and rings to the next
    m.add_ellipsoid(Vec3::new(a * 1.38, a * 0.95, a * 1.38), 1, Transform::IDENTITY, band);
    for k in 1..3 {
        let f = k as f32 / 3.0;
        m.add_torus(a + (b - a) * f, 0.0055, 10, 5, at(Vec3::Y * l * f), band);
    }
    if i == 1 && s == Shine::Scuffed {
        // it has been stepped on
        m.add_lathe(&[(0.022, 0.062), (0.034, 0.066), (0.034, 0.118), (0.021, 0.122)], 10, at(Vec3::new(0.002, 0.0, 0.0)), PLASTER);
    }
    if i == 2 {
        m.add_lathe(&[(b, l - 0.012), (0.030, l), (0.044, l + 0.020), (0.047, l + 0.034), (0.030, l + 0.030)], 12, Transform::IDENTITY, band);
    }
    m
}

/// The light on the end of it.
fn bulb(s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let (r, c) = match s {
        Shine::Scuffed => (0.046, Color::linear_rgb(1.5, 0.92, 0.22)),
        Shine::Clean => (0.054, Color::linear_rgb(2.7, 1.8, 0.50)),
        Shine::Gold => (0.062, Color::linear_rgb(3.2, 2.5, 1.10)),
    };
    m.add_ellipsoid(Vec3::new(r, r * 1.08, r), 2, Transform::IDENTITY, c);
    m
}

// ------------------------------------------------------------------ the epaulettes

/// Where they sit on his right shoulder; the other is its mirror. (Whoever wears a helmet twice as wide
/// as he is has to have shoulders to match, or nobody will ever know that he has any.)
const SHOULDERS: Vec3 = Vec3::new(0.236, 0.066, 0.034);
/// How much bigger than life they are, along the shoulder and round it.
const GRAND: Vec3 = Vec3::new(1.52, 1.24, 1.24);

/// The head of a gavel lying on a shoulder, its face outwards along +X.
fn gavel(s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let metal = worked(s, rgb(0.93, 0.66, 0.24));
    let groove = match s {
        Shine::Scuffed => rgb(0.24, 0.17, 0.14),
        Shine::Clean => rgb(0.42, 0.22, 0.10),
        Shine::Gold => UMBER,
    };
    let on = Transform::from_rotation(Quat::from_rotation_z(-FRAC_PI_2));
    let k = m.mark();
    m.add_lathe(
        &[(0.0, -0.004), (0.074, 0.0), (0.088, 0.010), (0.088, 0.044), (0.076, 0.056), (0.063, 0.066), (0.060, 0.100), (0.063, 0.134), (0.078, 0.146), (0.094, 0.156), (0.094, 0.200), (0.082, 0.214), (0.054, 0.218), (0.050, 0.212), (0.0, 0.212)],
        22,
        on,
        metal,
    );
    for (x, r) in [(0.066, 0.066), (0.134, 0.066)] {
        m.add_torus(r, 0.0095, 20, 6, on.with_translation(Vec3::X * x), groove);
    }
    m.add_torus(0.066, 0.006, 20, 5, on.with_translation(Vec3::X * 0.216), groove);
    m.paint_since(k, |p, _, c| c * (0.72 + 0.28 * ((p.y + 0.07) / 0.12).clamp(0.0, 1.0)));
    // what it is fastened by
    let felt = match s {
        Shine::Scuffed => rgb(0.36, 0.27, 0.22),
        Shine::Clean => rgb(0.66, 0.16, 0.22),
        Shine::Gold => rgb(0.93, 0.90, 0.86),
    };
    m.add_squircle(Vec3::new(0.115, 0.017, 0.098), 3.4, 2, at(Vec3::new(0.085, -0.074, 0.0)), felt);
    if s == Shine::Scuffed {
        // knocked about, and held together with tape
        for (x, a, r) in [(0.180, 0.9f32, 0.020), (0.022, 2.2, 0.024), (0.168, -0.6, 0.015)] {
            m.add_ellipsoid(Vec3::new(r, r, r * 0.6), 1, at(Vec3::new(x, a.sin() * 0.088, a.cos() * 0.088)), groove);
        }
        m.add_lathe(&[(0.060, 0.078), (0.069, 0.080), (0.069, 0.118), (0.060, 0.120)], 18, on, TAPE);
    } else {
        // tassels, as a judge would have them
        let (n, long, cord) = if s == Shine::Gold { (13, 0.100, GOLD) } else { (9, 0.072, CREAM) };
        for i in 0..n {
            let a = ((i as f32 + 0.5) / n as f32 - 0.5) * 2.5;
            let top = Vec3::new(0.182, -0.080 * a.cos(), 0.098 * a.sin());
            let l = long * (0.80 + 0.20 * a.cos());
            m.add_tube(&[top, top + Vec3::new(0.012, -l * 0.5, a.sin() * 0.006), top + Vec3::new(0.016, -l, a.sin() * 0.012)], &[0.0085, 0.0100, 0.0125], 6, Transform::IDENTITY, if i % 2 == 0 { cord } else { tone(cord, 0.84) });
        }
    }
    m.deform_since(0, |p| p * GRAND);
    m
}

// ------------------------------------------------------------------ the other glove

/// His left hand: white, three fingers and a thumb, and somebody much bigger's. As the suit's own glove
/// (`milo::glove_mesh`): the palm at the origin, the wrist +Y, the thumb -Z; the back of it is -X.
pub(super) fn other_glove(s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let (cloth, line, cuff) = match s {
        Shine::Scuffed => (rgb(0.80, 0.79, 0.77), rgb(0.40, 0.39, 0.44), rgb(0.70, 0.69, 0.68)),
        Shine::Clean => (rgb(0.98, 0.98, 1.0), rgb(0.14, 0.14, 0.22), rgb(0.99, 0.97, 0.93)),
        Shine::Gold => (REAL_GOLD, UMBER, rgb(1.0, 0.95, 0.84)),
    };
    let k = m.mark();
    m.add_squircle(Vec3::new(0.090, 0.118, 0.128), 2.5, 3, at(Vec3::new(0.0, -0.030, 0.0)), cloth);
    // fingers like sausages, never quite closed
    for (z, spread, l) in [(-0.082f32, -0.16f32, 0.150), (0.004, 0.0, 0.170), (0.088, 0.17, 0.142)] {
        let root = Vec3::new(0.0, -0.095, z);
        let way = Vec3::new(0.10, -1.0, spread).normalize();
        m.add_tube(&[root, root + way * l * 0.55, root + way * l + Vec3::X * 0.018], &[0.050, 0.053, 0.049], 12, Transform::IDENTITY, cloth);
        m.add_ellipsoid(Vec3::splat(0.0495), 2, at(root + way * l + Vec3::X * 0.018), cloth);
    }
    let (root, way) = (Vec3::new(0.016, -0.010, -0.095), Vec3::new(0.10, -0.42, -0.90).normalize());
    m.add_tube(&[root, root + way * 0.070, root + way * 0.125], &[0.046, 0.050, 0.046], 12, Transform::IDENTITY, cloth);
    m.add_ellipsoid(Vec3::splat(0.0465), 2, at(root + way * 0.125), cloth);
    // (darker between the fingers and under the cuff, or at fifteen metres it is a snowball)
    m.paint_since(k, |p, n, c| {
        let gap = ((p.y + 0.10).abs() * 9.0).min(1.0);
        let cuff = ((0.095 - p.y) / 0.05).clamp(0.0, 1.0);
        c * (0.80 + 0.20 * (n.y * 0.5 + 0.5)) * (0.86 + 0.14 * gap) * (0.78 + 0.22 * cuff)
    });
    // the three lines on the back of every glove that ever waved at anybody
    for z in [-0.056f32, 0.0, 0.056] {
        let on = |y: f32| Vec3::new(-0.090 * (1.0 - (z / 0.150).powi(2)).max(0.0).sqrt() - 0.004, y, z * (1.0 + (y + 0.02) * -0.9));
        m.add_tube(&[on(0.030), on(-0.015), on(-0.060)], &[0.005, 0.011, 0.005], 6, Transform::IDENTITY, line);
    }
    // the cuff: rolled, and never yet on a wrist it fitted
    let k = m.mark();
    m.add_lathe(&[(0.086, 0.070), (0.122, 0.074), (0.142, 0.092), (0.142, 0.116), (0.124, 0.134), (0.092, 0.138), (0.070, 0.120), (0.0, 0.112)], 24, Transform::IDENTITY, cuff);
    m.paint_since(k, |p, _, c| if p.y > 0.119 && Vec2::new(p.x, p.z).length() < 0.10 { c * 0.42 } else { c });
    match s {
        Shine::Scuffed => {
            // darned at the tip, patched on the back
            m.add_ellipsoid(Vec3::new(0.052, 0.026, 0.052), 2, at(Vec3::new(0.035, -0.292, 0.005)), rgb(0.62, 0.30, 0.30));
            let patch = at(Vec3::new(-0.076, 0.022, 0.078)).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.62, 0.0, 0.25));
            m.add_box(Vec3::new(0.014, 0.066, 0.066), patch, rgb(0.42, 0.55, 0.72));
            for (y, z) in [(0.036f32, 0.0f32), (-0.036, 0.0), (0.0, 0.036), (0.0, -0.036)] {
                m.add_box(Vec3::new(0.020, if y == 0.0 { 0.006 } else { 0.018 }, if y == 0.0 { 0.018 } else { 0.006 }), patch * at(Vec3::new(0.0, y, z)), CREAM);
            }
        }
        Shine::Clean => m.add_ellipsoid(Vec3::new(0.012, 0.018, 0.018), 2, at(Vec3::new(-0.143, 0.104, 0.0)), GOLD),
        Shine::Gold => m.add_ellipsoid(Vec3::new(0.014, 0.020, 0.020), 2, at(Vec3::new(-0.143, 0.104, 0.0)), rgb(0.90, 0.24, 0.30)),
    }
    m
}

// ------------------------------------------------------------------ the blades

/// Along the sole of a boot, from a spur behind the heel to a curl over the toe. In the boot's own space:
/// the ankle at the origin, the sole `SOLE` below it, the toe -Z.
fn blade(s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let steel = match s {
        Shine::Scuffed => rgb(0.50, 0.47, 0.48),
        Shine::Clean => rgb(0.86, 0.92, 1.0),
        Shine::Gold => REAL_GOLD,
    };
    let y = -SOLE - 0.020;
    let run = [
        (0.232, y + 0.105),
        (0.212, y + 0.048),
        (0.165, y + 0.010),
        (0.080, y),
        (-0.060, y - 0.002),
        (-0.175, y),
        (-0.250, y + 0.022),
        (-0.300, y + 0.075),
        (-0.305, y + 0.130),
        (-0.268, y + 0.160),
        (-0.235, y + 0.142),
    ];
    let path: Vec<Vec3> = run.iter().map(|(z, y)| Vec3::new(0.0, *y, *z)).collect();
    let k = m.mark();
    m.add_tube(&path, &[0.006, 0.017, 0.024, 0.026, 0.026, 0.026, 0.025, 0.022, 0.018, 0.013, 0.008], 8, Transform::IDENTITY, steel);
    // (a rod, pressed flat: an edge below and a back above)
    m.deform_since(k, |p| Vec3::new(p.x * 0.42, p.y, p.z));
    m.paint_since(k, |p, _, c| if p.y < y - 0.010 { (c * 1.5).min(Vec3::splat(1.0)) } else { c });
    // what holds it: two posts under the sole, a cup at the heel, a band over the instep
    let (post, band) = match s {
        Shine::Scuffed => (rgb(0.36, 0.33, 0.35), rgb(0.66, 0.55, 0.40)),
        Shine::Clean => (STEEL, rgb(0.93, 0.30, 0.32)),
        Shine::Gold => (UMBER, rgb(0.98, 0.95, 0.90)),
    };
    for z in [0.085, -0.150] {
        m.add_squircle(Vec3::new(0.030, 0.026, 0.036), 3.4, 1, at(Vec3::new(0.0, -SOLE + 0.004, z)), post);
    }
    for x in [-1.0f32, 1.0] {
        m.add_box(Vec3::new(0.012, 0.040, 0.300), at(Vec3::new(0.122 * x, -SOLE + 0.036, -0.040)), post);
    }
    let strap = |z: f32, high: f32| -> Vec<Vec3> {
        (0..=8)
            .map(|i| {
                let a = PI * i as f32 / 8.0;
                Vec3::new(0.128 * a.cos(), -SOLE + 0.030 + (high + SOLE - 0.030) * a.sin().max(0.0).powf(0.62), z)
            })
            .collect()
    };
    m.add_tube(&strap(-0.105, 0.036), &[0.0145; 9], 6, Transform::IDENTITY, band);
    if s == Shine::Scuffed {
        // rust where it was left out in the snow, a notch, and string for the other strap
        m.paint_since(k, |p, _, c| if (p.z * 41.0).sin() * (p.z * 17.0 + 1.0).sin() > 0.45 && p.y < -SOLE + 0.02 { c.lerp(Vec3::new(0.30, 0.10, 0.04), 0.75) } else { c });
        m.add_tube(&strap(-0.150, 0.026), &[0.007; 9], 5, Transform::IDENTITY, CREAM);
    } else {
        m.add_squircle(Vec3::new(0.026, 0.012, 0.024), 3.0, 1, at(Vec3::new(0.0, 0.050, -0.105)), if s == Shine::Gold { REAL_GOLD } else { STEEL });
    }
    m
}

// ------------------------------------------------------------------ the lamp

/// It stands on his left shoulder, over the epaulette, and looks where he looks.
const LAMP_AT: Vec3 = Vec3::new(-0.515, 0.330, 0.030);

/// The twin of the one on the Cosmonaut's shoulder: a can with two little doors, on an arm.
fn lamp(s: Shine) -> MeshData {
    let mut m = MeshData::new();
    let (can, dark) = match s {
        Shine::Scuffed => (rgb(0.50, 0.52, 0.50), rgb(0.26, 0.27, 0.32)),
        Shine::Clean => (rgb(0.92, 0.91, 0.86), rgb(0.24, 0.30, 0.42)),
        Shine::Gold => (REAL_GOLD, UMBER),
    };
    // from the strap, out behind the epaulette and up
    let hold = -LAMP_AT + Vec3::new(-0.175, 0.020, 0.080);
    m.add_tube(&[hold, -LAMP_AT + Vec3::new(-0.330, 0.045, 0.205), Vec3::new(0.020, -0.190, 0.150), Vec3::new(0.0, -0.078, 0.012)], &[0.024, 0.024, 0.021, 0.020], 8, Transform::IDENTITY, dark);
    // a fork, and the can in it, bent a little down to where his feet will be
    let out = Vec3::new(0.0, -0.10, -1.0).normalize();
    for x in [-1.0f32, 1.0] {
        m.add_tube(&[Vec3::new(0.0, -0.074, 0.010), Vec3::new(0.080 * x, -0.052, 0.006), Vec3::new(0.092 * x, 0.004, 0.0)], &[0.013, 0.013, 0.013], 6, Transform::IDENTITY, dark);
        m.add_ellipsoid(Vec3::splat(0.019), 1, at(Vec3::new(0.094 * x, 0.004, 0.0)), can);
    }
    let k = m.mark();
    m.add_lathe(&[(0.0, -0.092), (0.034, -0.090), (0.040, -0.074), (0.062, -0.066), (0.078, -0.036), (0.080, 0.030), (0.092, 0.052), (0.094, 0.064), (0.080, 0.066), (0.074, 0.040), (0.0, 0.034)], 20, along(Vec3::ZERO, out), can);
    m.paint_since(k, |p, _, c| c * (0.74 + 0.26 * ((p.y + 0.07) / 0.11).clamp(0.0, 1.0)));
    m.add_torus(0.079, 0.0075, 20, 5, along(out * -0.004, out), dark);
    for x in [-1.0f32, 1.0] {
        m.add_box(Vec3::new(0.050, 0.104, 0.008), at(out * 0.074 + Vec3::X * 0.112 * x).with_rotation(Quat::from_rotation_y(-0.62 * x)), dark);
    }
    if s == Shine::Scuffed {
        m.add_lathe(&[(0.079, -0.032), (0.086, -0.030), (0.086, 0.006), (0.079, 0.008)], 18, along(Vec3::ZERO, out), TAPE);
        m.add_ellipsoid(Vec3::new(0.020, 0.020, 0.012), 1, at(Vec3::new(0.030, 0.066, 0.022)), dark);
    }
    m
}

/// A part by itself, for whoever takes a picture of it (`ui::still`): what is solid of it, what shines, and
/// the side it is best seen from (+Y up the picture, +Z out of it).
pub fn portrait(part: Part, s: Shine) -> (MeshData, MeshData, Quat) {
    let turn = |round: f32, tip: f32| Quat::from_rotation_x(tip) * Quat::from_rotation_y(round);
    let (mut solid, mut glow) = (MeshData::new(), MeshData::new());
    let side = match part {
        Part::Feeler => {
            // (bent over, as it is when it has smelled something; and thicker than life, or it is a hair)
            let mut on = Transform::from_scale(Vec3::new(1.7, 1.0, 1.7));
            for i in 0..3 {
                solid.append(&stalk(i, s), on);
                on = on * at(Vec3::Y * STALK[i]) * Transform::from_rotation(Quat::from_rotation_z(-0.62));
            }
            glow.append(&bulb(s), Transform::from_translation(on.translation).with_scale(Vec3::splat(1.5)));
            turn(0.0, 0.20)
        }
        Part::Epaulettes => {
            solid = gavel(s);
            turn(-0.85, 0.42)
        }
        Part::OtherGlove => {
            // (held up: that is what it does)
            solid.append(&other_glove(s), Transform::from_rotation(Quat::from_rotation_x(PI)));
            turn(FRAC_PI_2 + 0.28, 0.10)
        }
        Part::Blades => {
            solid = blade(s);
            turn(FRAC_PI_2 - 0.45, 0.22)
        }
        Part::Lamp => {
            solid = lamp(s);
            glow = flame(Burns::On);
            turn(PI - 0.62, 0.12)
        }
    };
    (solid, glow, side)
}

/// How bright the lamp is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Burns {
    /// It has been on once, this run.
    Out,
    /// A wick's worth: it is there if it is needed.
    Pilot,
    On,
}

/// The glass in front, and the little window behind by which whoever follows him can tell.
fn flame(b: Burns) -> MeshData {
    let mut m = MeshData::new();
    let out = Vec3::new(0.0, -0.10, -1.0).normalize();
    let c = match b {
        Burns::Out => Color::linear_rgb(0.020, 0.020, 0.028),
        Burns::Pilot => Color::linear_rgb(1.15, 0.52, 0.12),
        Burns::On => Color::linear_rgb(5.2, 3.6, 1.5),
    };
    m.add_lathe(&[(0.075, 0.040), (0.060, 0.056), (0.030, 0.066), (0.0, 0.069)], 18, along(Vec3::ZERO, out), c);
    m.add_lathe(&[(0.031, 0.086), (0.026, 0.096), (0.0, 0.100)], 12, along(Vec3::ZERO, -out), c);
    m
}

// ------------------------------------------------------------------ the map on his shell

/// Which plate each world is on, in degrees round the middle one.
const PLATES: [(PlanetKind, f32); 6] = [
    (PlanetKind::Moon, 90.0),
    (PlanetKind::Mars, 30.0),
    (PlanetKind::Pebble, -30.0),
    (PlanetKind::Brrrr9, -90.0),
    (PlanetKind::DarkMoon, -150.0),
    (PlanetKind::Home, 150.0),
];

/// A brush, on the shell: what is painted is said in the plane of the disc the shell is modelled over
/// (`milo::turtle_shell`), and lies on it like paint, one coat over the other.
struct Brush<'a> {
    m: &'a mut MeshData,
    /// Where the picture's own middle is, and how big a unit of it is.
    mid: Vec2,
    size: f32,
    coat: f32,
}

impl Brush<'_> {
    fn on(p: Vec2, h: f32) -> (Vec3, Vec3) {
        let w = (1.0 - p.length_squared().min(0.93)).sqrt();
        let n = Vec3::new(p.x / SHELL_R.x, p.y / SHELL_R.y, w / SHELL_R.z).normalize();
        (SHELL_AT + Vec3::new(p.x * SHELL_R.x, p.y * SHELL_R.y, w * SHELL_R.z) + n * h, n)
    }

    /// A patch of colour with this outline (it has to be seen whole from its middle).
    fn blob(&mut self, mid: Vec2, edge: &[Vec2], color: Color) {
        let mut verts = Vec::new();
        let mut norms = Vec::new();
        let (n, rings) = (edge.len(), 3usize);
        let mut put = |p: Vec2| {
            let (q, n) = Self::on(self.mid + p * self.size, self.coat);
            verts.push(q);
            norms.push(n);
        };
        put(mid);
        for r in 1..=rings {
            edge.iter().for_each(|e| put(mid.lerp(*e, r as f32 / rings as f32)));
        }
        let mut tris = Vec::new();
        let id = |r: usize, i: usize| (1 + (r - 1) * n + i % n) as u32;
        for i in 0..n {
            tris.extend([0, id(1, i), id(1, i + 1)]);
            for r in 1..rings {
                tris.extend([id(r, i), id(r + 1, i), id(r + 1, i + 1), id(r, i), id(r + 1, i + 1), id(r, i + 1)]);
            }
        }
        // counter-clockwise as you look at his back, whichever way round the outline was said
        let area: f32 = (0..n).map(|i| edge[i].perp_dot(edge[(i + 1) % n])).sum();
        if area < 0.0 {
            tris.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
        }
        self.m.push(&verts, &norms, &tris, Transform::IDENTITY, color);
        self.coat += 0.0011;
    }

    fn oval(&mut self, mid: (f32, f32), r: (f32, f32), color: Color) {
        self.turned_oval(mid, r, 0.0, color);
    }

    fn turned_oval(&mut self, mid: (f32, f32), r: (f32, f32), turn: f32, color: Color) {
        let mid = Vec2::from(mid);
        let q = Vec2::from_angle(turn);
        let edge: Vec<Vec2> = (0..18).map(|i| i as f32 / 18.0 * TAU).map(|a| mid + q.rotate(Vec2::new(a.cos() * r.0, a.sin() * r.1))).collect();
        self.blob(mid, &edge, color);
    }

    fn shape(&mut self, mid: (f32, f32), edge: &[(f32, f32)], color: Color) {
        let edge: Vec<Vec2> = edge.iter().map(|p| Vec2::from(*p)).collect();
        self.blob(Vec2::from(mid), &edge, color);
    }

    /// One stroke of a brush this wide, round at both ends.
    fn stroke(&mut self, path: &[(f32, f32)], wide: f32, color: Color) {
        let p: Vec<Vec2> = path.iter().map(|p| Vec2::from(*p)).collect();
        let (mut verts, mut norms, mut tris) = (Vec::new(), Vec::new(), Vec::new());
        let coat = self.coat;
        let mut put = |p: Vec2, size: f32, mid: Vec2| {
            let (q, n) = Self::on(mid + p * size, coat);
            verts.push(q);
            norms.push(n);
        };
        let n = p.len();
        for i in 0..n {
            let d = (p[(i + 1).min(n - 1)] - p[i.saturating_sub(1)]).normalize_or(Vec2::X);
            let side = d.perp() * wide * 0.5;
            put(p[i] + side, self.size, self.mid);
            put(p[i] - side, self.size, self.mid);
        }
        for i in 0..n as u32 - 1 {
            let a = i * 2;
            tris.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
        }
        self.m.push(&verts, &norms, &tris, Transform::IDENTITY, color);
        for end in [p[0], p[n - 1]] {
            let edge: Vec<Vec2> = (0..8).map(|i| end + Vec2::from_angle(i as f32 / 8.0 * TAU) * wide * 0.5).collect();
            self.coat = coat;
            self.blob(end, &edge, color);
        }
        self.coat = coat + 0.0011;
    }
}

/// How high over the shell the first coat is: clear of the highest there is of a plate.
const COAT: f32 = 0.0505;

/// Fill a plate with its world's own colour, inside its rim, as somebody does who was told to stay
/// inside the lines.
fn ground(m: &mut MeshData, deg: f32, color: Color, seed: f32) {
    let polar = |a: f32, r: f32| Vec2::from_angle(a.to_radians()) * r;
    let shaky = |i: usize| 0.010 * ((i as f32 * 2.7 + seed).sin() + (i as f32 * 5.3 + seed * 2.0).sin());
    let (a, b) = (polar(deg - 30.0, 0.46), polar(deg + 30.0, 0.46));
    let mut edge = Vec::new();
    for i in 0..5 {
        edge.push(a.lerp(b, 0.17 + 0.66 * i as f32 / 4.0) + polar(deg, 0.072 + shaky(i)));
    }
    edge.push(polar(deg + 21.5, 0.660 + shaky(9)));
    for i in 0..7 {
        edge.push(polar(deg + 23.0 - 46.0 * i as f32 / 6.0, 0.875 + shaky(i + 11)));
    }
    edge.push(polar(deg - 21.5, 0.660 + shaky(21)));
    let mid = polar(deg, 0.70);
    let mut b = Brush { m, mid: Vec2::ZERO, size: 1.0, coat: COAT };
    b.blob(mid, &edge, color);
}

/// What he has painted there. All of it is upright, whichever plate it is on, about one across.
fn picture(b: &mut Brush, world: PlanetKind) {
    let ink = rgb(0.13, 0.12, 0.22);
    let arc = |mid: (f32, f32), r: (f32, f32), from: f32, to: f32| -> Vec<(f32, f32)> {
        (0..=8).map(|i| (from + (to - from) * i as f32 / 8.0).to_radians()).map(|a| (mid.0 + a.cos() * r.0, mid.1 + a.sin() * r.1)).collect()
    };
    match world {
        // a crater with a smile
        PlanetKind::Moon => {
            b.oval((0.0, 0.0), (0.66, 0.50), rgb(0.96, 0.95, 1.0));
            b.oval((0.02, -0.03), (0.50, 0.36), rgb(0.50, 0.47, 0.72));
            for x in [-0.17, 0.19] {
                b.oval((x, 0.09), (0.065, 0.095), ink);
            }
            b.stroke(&arc((0.01, 0.0), (0.27, 0.22), 200.0, 340.0), 0.085, ink);
        }
        // a cactus, with a flower in its hair
        PlanetKind::Mars => {
            let green = rgb(0.20, 0.56, 0.34);
            b.stroke(&[(0.0, -0.52), (0.0, -0.1), (0.0, 0.36)], 0.32, green);
            b.stroke(&[(0.0, -0.12), (-0.30, -0.10), (-0.36, 0.02), (-0.36, 0.20)], 0.19, green);
            b.stroke(&[(0.0, -0.24), (0.28, -0.22), (0.34, -0.10), (0.34, 0.06)], 0.19, green);
            for (x, y) in [(-0.05, 0.22), (0.06, 0.05), (-0.04, -0.14), (0.05, -0.34)] {
                b.stroke(&[(x, y), (x, y - 0.09)], 0.040, rgb(0.86, 0.96, 0.72));
            }
            for i in 0..5 {
                let a = (90.0 + 72.0 * i as f32).to_radians();
                b.oval((a.cos() * 0.12, 0.50 + a.sin() * 0.11), (0.085, 0.085), rgb(1.0, 0.56, 0.74));
            }
            b.oval((0.0, 0.50), (0.06, 0.06), rgb(1.0, 0.86, 0.34));
        }
        // a marble, and somebody's window in it
        PlanetKind::Pebble => {
            b.oval((0.0, 0.0), (0.54, 0.52), rgb(0.15, 0.36, 0.66));
            b.oval((0.0, 0.0), (0.46, 0.44), rgb(0.42, 0.76, 0.96));
            b.stroke(&[(-0.38, -0.12), (-0.18, 0.14), (0.06, 0.04), (0.20, -0.14), (0.40, 0.08)], 0.19, rgb(0.98, 0.78, 0.22));
            b.stroke(&[(-0.30, -0.26), (-0.10, -0.06), (0.10, -0.20), (0.26, -0.32)], 0.11, rgb(0.92, 0.32, 0.30));
            b.turned_oval((-0.18, 0.27), (0.13, 0.065), 0.5, Color::WHITE);
        }
        // a skate
        PlanetKind::Brrrr9 => {
            let boot = rgb(0.98, 0.98, 1.0);
            b.stroke(&[(-0.56, -0.44), (-0.2, -0.47), (0.2, -0.47), (0.50, -0.42), (0.62, -0.28)], 0.090, rgb(0.24, 0.30, 0.46));
            for x in [-0.28, 0.22] {
                b.stroke(&[(x, -0.44), (x, -0.22)], 0.085, rgb(0.24, 0.30, 0.46));
            }
            b.shape((-0.12, -0.06), &[(-0.42, -0.24), (0.42, -0.24), (0.50, -0.12), (0.40, 0.02), (0.14, 0.08), (0.05, 0.20), (0.05, 0.54), (-0.36, 0.54), (-0.36, 0.10)], boot);
            b.stroke(&[(-0.38, 0.50), (0.07, 0.50)], 0.12, rgb(0.90, 0.24, 0.30));
            for y in [0.12, 0.27] {
                b.stroke(&[(-0.10, y), (0.10, y + 0.03)], 0.055, rgb(0.90, 0.24, 0.30));
            }
        }
        // an eye. It was open when he painted it
        PlanetKind::DarkMoon => {
            let lid = |h: f32| -> Vec<(f32, f32)> { (0..20).map(|i| i as f32 / 20.0 * TAU).map(|a| (a.cos() * 0.62, a.sin() * h * a.sin().abs().powf(0.35))).collect() };
            b.shape((0.0, 0.0), &lid(0.42), rgb(0.96, 0.95, 0.88));
            b.oval((0.0, 0.01), (0.27, 0.32), rgb(0.62, 0.40, 0.94));
            b.oval((0.0, 0.01), (0.12, 0.24), rgb(0.05, 0.04, 0.12));
            b.oval((0.08, 0.13), (0.055, 0.065), Color::WHITE);
            for (x, l) in [(-0.42f32, 0.16f32), (-0.15, 0.22), (0.15, 0.22), (0.42, 0.16)] {
                let y = 0.40 * (1.0 - (x / 0.72).powi(2)).sqrt() + 0.02;
                b.stroke(&[(x, y), (x * 1.22, y + l)], 0.060, rgb(0.96, 0.95, 0.88));
            }
        }
        // a green hill with a door in it
        _ => {
            b.shape((0.0, -0.34), &[(-0.78, -0.46), (0.78, -0.46), (0.68, -0.18), (0.46, 0.12), (0.20, 0.27), (-0.06, 0.29), (-0.34, 0.19), (-0.60, -0.08)], rgb(0.34, 0.70, 0.30));
            b.shape((0.02, -0.24), &[(-0.16, -0.46), (0.20, -0.46), (0.20, -0.08), (0.14, 0.03), (0.02, 0.08), (-0.10, 0.03), (-0.16, -0.08)], rgb(0.80, 0.24, 0.20));
            b.oval((0.12, -0.22), (0.040, 0.040), rgb(1.0, 0.86, 0.34));
            b.stroke(&[(0.36, 0.20), (0.36, 0.42)], 0.13, rgb(0.66, 0.38, 0.28));
            b.oval((-0.40, 0.40), (0.14, 0.14), rgb(1.0, 0.88, 0.36));
        }
    }
}

/// The ground each of them is painted on.
fn colour_of(world: PlanetKind) -> Color {
    match world {
        PlanetKind::Moon => rgb(0.74, 0.71, 0.92),
        PlanetKind::Mars => rgb(0.95, 0.56, 0.30),
        PlanetKind::Pebble => rgb(1.0, 0.89, 0.66),
        PlanetKind::Brrrr9 => rgb(0.52, 0.83, 0.96),
        PlanetKind::DarkMoon => rgb(0.21, 0.15, 0.40),
        _ => rgb(0.62, 0.86, 1.0),
    }
}

/// Whom that shell was meant to be all along: on the middle plate, when there is nothing left to paint
/// round it. (His face, from the front. Milo has it by heart.)
fn whom(m: &mut MeshData) {
    let mut b = Brush { m, mid: Vec2::ZERO, size: 0.36, coat: COAT + 0.002 };
    let ink = rgb(0.10, 0.12, 0.14);
    let hexagon: Vec<Vec2> = (0..12)
        .map(|i| {
            let r = if i % 2 == 0 { 0.93 } else { 0.82 };
            Vec2::from_angle(i as f32 / 12.0 * TAU) * r
        })
        .collect();
    b.blob(Vec2::ZERO, &hexagon, rgb(1.0, 0.86, 0.46));
    b.oval((0.0, -0.02), (0.62, 0.54), tone(TURTLE_SKIN, 0.62));
    b.oval((0.0, -0.02), (0.56, 0.48), TURTLE_SKIN);
    // eyes a good way apart, the lids never quite up
    for s in [-1.0f32, 1.0] {
        b.oval((0.29 * s, 0.10), (0.175, 0.190), Color::WHITE);
        b.oval((0.27 * s, 0.065), (0.100, 0.125), ink);
        b.oval((0.27 * s + 0.035, 0.115), (0.034, 0.040), Color::WHITE);
        b.shape((0.29 * s, 0.23), &[(0.29 * s - 0.20, 0.135), (0.29 * s + 0.20, 0.135), (0.29 * s + 0.18, 0.25), (0.29 * s, 0.315), (0.29 * s - 0.18, 0.25)], tone(TURTLE_SKIN, 0.80));
        b.oval((0.055 * s, -0.115), (0.024, 0.034), ink);
    }
    // and the corners of the mouth, down by less than you could swear to
    b.stroke(&[(-0.24, -0.285), (-0.12, -0.245), (0.0, -0.235), (0.12, -0.245), (0.24, -0.285)], 0.052, ink);
}

/// Everything painted on the shell of somebody who has been to these worlds.
fn painted(worn: Worn) -> MeshData {
    let mut m = MeshData::new();
    for (i, (world, deg)) in PLATES.into_iter().enumerate() {
        if worn.parts.plate(world) {
            ground(&mut m, deg, colour_of(world), 3.0 + i as f32 * 1.7);
            let mid = Vec2::from_angle(deg.to_radians()) * 0.715;
            picture(&mut Brush { m: &mut m, mid, size: 0.215, coat: COAT + 0.0015 }, world);
        }
    }
    if PLATES.into_iter().all(|(w, _)| worn.parts.plate(w)) {
        whom(&mut m);
    }
    m
}

// ------------------------------------------------------------------ hanging it on him

/// A piece that moves by itself.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Stalk(u8),
    Bulb,
    /// His left, his right.
    Gavel(u8),
    Flame,
}

/// What somebody's pieces know about him, and what they are up to. On whoever wears any.
#[derive(Component, Clone, Copy)]
pub struct Gear {
    /// Which way the nearest thing is that he has not found, and how many metres off.
    pub scent: Option<(Vec3, f32)>,
    /// A blow has been overruled, not so long ago.
    pub spent: bool,
    /// The lamp has been on, this run.
    pub out: bool,
    feeler: Option<[Entity; 4]>,
    gavels: Option<[Entity; 2]>,
    flame: Option<(Entity, Option<Entity>)>,
    root: Vec3,
    tip: (Vec3, Vec3, Vec3),
    /// How far it is on its way over to what it smells.
    lean: f32,
    /// How ready the gavels are (a spring round nought: spent, or one), and how fast that changes.
    up: Vec2,
    /// Seconds since they last had something to say, and since the lamp came on.
    tock: f32,
    lit: f32,
    burns: Option<Burns>,
    clock: f32,
}

impl Gear {
    /// A blow was overruled.
    fn say(&mut self) {
        self.tock = 0.0;
        self.up.y = 9.0;
    }
}

/// Hang on a rig that has just been built whatever its look has on. (What of it takes the place of
/// something the suit had is done where that is made: `milo::build`.)
#[allow(clippy::too_many_arguments)]
pub(super) fn hang(
    commands: &mut Commands,
    root: Entity,
    rig: &Rig,
    look: &SuitLook,
    beam: Beam,
    meshes: &mut Assets<Mesh>,
    (paint, shiny, glow): (&Handle<StandardMaterial>, &Handle<StandardMaterial>, &Handle<StandardMaterial>),
) {
    let worn = look.worn;
    if worn.parts == default() {
        commands.entity(root).remove::<Gear>();
        return;
    }
    // (what is polished takes a highlight, and what is scuffed does not)
    let coat = |s: Shine| if s == Shine::Scuffed { paint.clone() } else { shiny.clone() };
    let mut gear = Gear {
        scent: None,
        spent: false,
        out: false,
        feeler: None,
        gavels: None,
        flame: None,
        root: root_of(look.helmet),
        tip: default(),
        lean: 0.0,
        up: Vec2::new(1.0, 0.0),
        tock: 9.0,
        lit: 99.0,
        burns: None,
        clock: 0.0,
    };
    if PLATES.into_iter().any(|(w, _)| worn.parts.plate(w)) {
        let been = PLATES.into_iter().fold(0u8, |a, (w, _)| a << 1 | u8::from(worn.parts.plate(w)));
        let mesh = shared(meshes, key("painted", been), || painted(worn).build());
        commands.spawn((ChildOf(rig.body), Mesh3d(mesh), MeshMaterial3d(paint.clone()), NotShadowCaster, Transform::IDENTITY));
    }
    if let Some(s) = worn.parts.shine(Part::Feeler) {
        let mut on = rig.head;
        let mut all = [Entity::PLACEHOLDER; 4];
        let mut foot = at(Vec3::Y * DOME_UP + gear.root);
        for (i, e) in all.iter_mut().take(3).enumerate() {
            let mesh = shared(meshes, key("stalk", (i, s as u8)), || stalk(i, s).build());
            *e = commands.spawn((ChildOf(on), Piece::Stalk(i as u8), Mesh3d(mesh), MeshMaterial3d(coat(s)), foot)).id();
            (on, foot) = (*e, at(Vec3::Y * STALK[i]));
        }
        let mesh = shared(meshes, key("feeler's bulb", s as u8), || bulb(s).build());
        all[3] = commands.spawn((ChildOf(on), Piece::Bulb, Mesh3d(mesh), MeshMaterial3d(glow.clone()), NotShadowCaster, at(Vec3::Y * (STALK[2] + 0.052)))).id();
        gear.feeler = Some(all);
    }
    if let Some(s) = worn.parts.shine(Part::Epaulettes) {
        let mesh = shared(meshes, key("gavel", s as u8), || gavel(s).build());
        gear.gavels = Some([0u8, 1].map(|i| commands.spawn((ChildOf(rig.body), Piece::Gavel(i), Mesh3d(mesh.clone()), MeshMaterial3d(coat(s)), resting(i, 1.0, 9.0))).id()));
    }
    if let Some(s) = worn.parts.shine(Part::Blades) {
        let mesh = shared(meshes, key("blade", s as u8), || blade(s).build());
        for boot in rig.boots {
            commands.spawn((ChildOf(boot), Mesh3d(mesh.clone()), MeshMaterial3d(coat(s)), Transform::IDENTITY));
        }
    }
    if let Some(s) = worn.parts.shine(Part::Lamp) {
        let mesh = shared(meshes, key("shoulder lamp", s as u8), || lamp(s).build());
        let lamp = commands.spawn((ChildOf(rig.body), Mesh3d(mesh), MeshMaterial3d(coat(s)), at(LAMP_AT))).id();
        let glass = commands.spawn((ChildOf(lamp), Piece::Flame, Mesh3d(wick(meshes, Burns::Pilot)), MeshMaterial3d(glow.clone()), NotShadowCaster, Transform::IDENTITY)).id();
        let light = (beam != Beam::Off).then(|| {
            commands
                .spawn((ChildOf(lamp), PointLight { color: Color::srgb(1.0, 0.72, 0.36), intensity: 0.0, range: 16.0, shadows_enabled: false, ..default() }, at(Vec3::new(-0.15, 0.55, -0.35))))
                .id()
        });
        gear.flame = Some((glass, light));
    }
    commands.entity(root).insert(gear);
}

fn wick(meshes: &mut Assets<Mesh>, b: Burns) -> Handle<Mesh> {
    shared(meshes, key("flame", b), || flame(b).build())
}

/// A gavel on his shoulder: `up` is how ready it is, `tock` how long ago it had something to say.
fn resting(i: u8, up: f32, tock: f32) -> Transform {
    let s = if i == 0 { -1.0 } else { 1.0 };
    // spent, they hang their heads; ready, they stick up a little further out than is decent
    let droop = -0.62 * (1.0 - up).clamp(-0.6, 1.4) + 0.10;
    // and to say it they both come up and knock on his helmet, twice
    let knock = if tock < 0.42 { 1.05 * (tock / 0.42 * TAU).sin().abs() * (1.0 - tock / 0.42 * 0.45) } else { 0.0 };
    let q = Quat::from_rotation_z((droop + knock) * s) * Quat::from_rotation_y(if i == 0 { PI } else { 0.0 });
    let size = 1.0 + 0.10 * knock;
    Transform::from_translation(SHOULDERS * Vec3::new(s, 1.0, 1.0)).with_rotation(q).with_scale(Vec3::splat(size))
}

// ------------------------------------------------------------------ moving it

/// What everybody's pieces have to be told, on every machine: his own sheet where he is played, his
/// health on the wire where he is only drawn; and what lies about in the world, which is the same
/// everywhere.
#[allow(clippy::type_complexity)]
pub fn sense(
    planet: Option<Res<crate::planet::CurrentPlanet>>,
    things: Query<(&crate::interact::Interactable, &Transform), Without<Gear>>,
    mut saved: MessageReader<ItemFxMsg>,
    mut who: Query<(Entity, &mut Gear, &mut Milo, &Transform, Option<&Player>, Option<&PlayerState>, Option<&PlayerVitals>, Option<&PlayerId>)>,
    (mut sounds, mut words): (MessageWriter<SfxAt>, MessageWriter<NumberMsg>),
) {
    let up: Vec<u8> = saved
        .read()
        .filter_map(|m| match m.fx {
            ItemFx::DeathSave { owner, save: DeathSave::Lamp, .. } => Some(owner),
            _ => None,
        })
        .collect();
    for (e, mut g, mut milo, tf, body, sheet, vitals, id) in &mut who {
        let (spent, out) = match (sheet, vitals) {
            (Some(ps), _) if body.is_some() => (ps.overruled > 0.0, ps.lamp_used),
            (_, Some(v)) => (v.status & VITALS_OVERRULED != 0, v.status & VITALS_LAMP_OUT != 0),
            _ => (false, false),
        };
        if spent && !g.spent {
            g.say();
            sounds.write(SfxAt::of(e, Sfx::Tock, tf.translation));
            words.write(NumberMsg { pos: tf.translation, amount: 0.0, kind: NumKind::Overruled });
        }
        (g.spent, g.out) = (spent, out);
        if id.is_some_and(|id| up.contains(&id.0)) {
            // down he goes; and then there is a light
            g.lit = 0.0;
            milo.floor(FLOORED);
        }
        g.scent = match (&planet, milo.look.worn.parts.shine(Part::Feeler)) {
            (Some(planet), Some(shine)) if id.is_some() => {
                let here = body.map_or(tf.translation.normalize_or(Vec3::Y), |p| p.dir);
                let left = things.iter().filter(|(i, _)| !i.used).map(|(i, t)| (i.kind, t.translation.normalize_or(Vec3::Y)));
                parts::scent(shine, here, planet.radius, left)
            }
            _ => None,
        };
    }
}

/// How long he lies there before he is on his way up again.
const FLOORED: f32 = 0.55;
/// The lamp stays on for so long, and dies away over the last of it.
const BURNS: f32 = 5.0;

/// Move what moves by itself. After he has been posed, by whoever posed him.
#[allow(clippy::type_complexity)]
pub fn act(
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut who: Query<(&Transform, &Milo, &mut Gear), Without<Piece>>,
    limbs: Query<&Transform, (With<MiloPart>, Without<Milo>, Without<Piece>)>,
    mut pieces: Query<(&Piece, &mut Transform, &mut Mesh3d), Without<Milo>>,
    mut lights: Query<&mut PointLight>,
) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0.0 {
        return;
    }
    for (body, milo, mut g) in &mut who {
        let g = &mut *g;
        g.clock += dt;
        g.tock += dt;
        g.lit += dt;
        let t = g.clock;
        if let Some(gavels) = g.gavels {
            // a spring: when they are ready again they come up all at once, and a bit too far
            let want = if g.spent && g.tock > 0.42 { 0.0 } else { 1.0 };
            let sub = (dt / 0.012).ceil().max(1.0);
            for _ in 0..sub as u32 {
                g.up.y += ((want - g.up.x) * if want > 0.5 { 240.0 } else { 60.0 } - g.up.y * if want > 0.5 { 10.0 } else { 13.0 }) * dt / sub;
                g.up.x += g.up.y * dt / sub;
            }
            for (i, e) in gavels.into_iter().enumerate() {
                if let Ok((_, mut tf, _)) = pieces.get_mut(e) {
                    *tf = resting(i as u8, g.up.x, g.tock);
                }
            }
        }
        if let Some((glass, light)) = g.flame {
            let on = g.lit < BURNS;
            let burns = if on { Burns::On } else if g.out { Burns::Out } else { Burns::Pilot };
            if g.burns != Some(burns) {
                g.burns = Some(burns);
                if let Ok((_, _, mut mesh)) = pieces.get_mut(glass) {
                    mesh.0 = wick(&mut meshes, burns);
                }
            }
            if let Some(mut l) = light.and_then(|e| lights.get_mut(e).ok()) {
                // up in a breath, and down over seconds
                let k = if on { (g.lit / 0.12).min(1.0) * (1.0 - super::smooth(BURNS * 0.45, BURNS, g.lit)) } else { 0.0 };
                let want = crate::sets::lumens(2600.0, 2.2) * k;
                if l.intensity != want {
                    l.intensity = want;
                }
            }
        }
        let Some(feeler) = g.feeler else { continue };
        let (Ok(pivot), Ok(head)) = (limbs.get(milo.parts.pivot), limbs.get(milo.parts.head)) else { continue };
        // from the helmet's own frame to the world's
        let frame = body.compute_affine() * pivot.compute_affine() * head.compute_affine();
        let (_, turned, _) = frame.to_scale_rotation_translation();
        let pin = Vec3::Y * DOME_UP + g.root;
        let out = (g.root.normalize() + Vec3::Y * 0.55).normalize();
        // ---- where it wants to be: up and a little out; over towards what he has not found
        let (mut want, mut quiver) = (out, 0.0);
        let near = g.scent.map_or(0.0, |(_, far)| 1.0 - super::smooth(0.0, parts::QUIVERS, far));
        super::ease(&mut g.lean, if g.scent.is_some() { 0.62 + 0.38 * near } else { 0.0 }, 3.0, dt);
        if let Some((way, _)) = g.scent {
            let way = turned.inverse() * way;
            // (right over it, it points down at the thing)
            let to = (way * 1.10 + out * (0.62 - 0.50 * near)).normalize_or(out);
            want = out.slerp_to(to, g.lean);
            quiver = near;
        }
        let idle = Vec3::new((t * 1.3).sin() * 0.055, 0.0, (t * 0.9 + 1.0).sin() * 0.055) * (1.0 - quiver);
        let shake = Vec3::new((t * 39.0).sin(), (t * 47.0 + 1.0).sin(), (t * 43.0 + 2.0).sin()) * 0.085 * quiver;
        want = (want + idle + shake).normalize_or(out);
        // ---- and where it is: on a spring, in the world
        let to = |v: Vec3| frame.transform_point3(v);
        let long = REACH * body.scale.x.max(1e-3);
        let mut tip = (g.tip.0 * long, g.tip.1 * long, g.tip.2 * long);
        let there = super::trail(&mut tip, to(pin + want * REACH), 210.0, 7.5, dt);
        g.tip = (tip.0 / long, tip.1 / long, tip.2 / long);
        let is = (frame.inverse().transform_point3(there) - pin).normalize_or(want);
        // each length takes its share of the bend, the last the most
        let bend = Quat::from_rotation_arc(out, is);
        let stands = Quat::from_rotation_arc(Vec3::Y, out);
        for (i, e) in feeler.into_iter().enumerate() {
            let Ok((piece, mut tf, _)) = pieces.get_mut(e) else { continue };
            match piece {
                Piece::Stalk(0) => tf.rotation = Quat::IDENTITY.slerp(bend, 0.42) * stands,
                Piece::Stalk(_) => {
                    // (in the frame of the length before it, which has been turned already)
                    let share = [0.0, 0.62, 0.78][i.min(2)];
                    let q = stands.inverse() * bend * stands;
                    tf.rotation = Quat::IDENTITY.slerp(q, share);
                }
                _ => tf.scale = Vec3::splat(1.0 + 0.10 * (t * 2.2).sin() + 0.16 * quiver * (t * 7.0).sin()),
            }
        }
    }
}

trait Slerp {
    fn slerp_to(self, to: Vec3, k: f32) -> Vec3;
}

impl Slerp for Vec3 {
    /// Some of the way round from one direction to another.
    fn slerp_to(self, to: Vec3, k: f32) -> Vec3 {
        Quat::IDENTITY.slerp(Quat::from_rotation_arc(self, to), k) * self
    }
}

/// Headless self-check: every piece is made in every state of repair, no two states are the same thing in
/// another place, none of them is looked into from outside, and the shell is painted for every world.
pub fn self_check() -> Result<(), String> {
    let all = [Shine::Scuffed, Shine::Clean, Shine::Gold];
    let pieces: [(&str, fn(Shine) -> MeshData); 6] = [
        ("stalk", |s| {
            let mut m = stalk(0, s);
            m.append(&stalk(1, s), at(Vec3::Y * STALK[0]));
            m.append(&stalk(2, s), at(Vec3::Y * (STALK[0] + STALK[1])));
            m
        }),
        ("bulb", bulb),
        ("gavel", gavel),
        ("glove", other_glove),
        ("blade", blade),
        ("lamp", lamp),
    ];
    for (name, make) in pieces {
        let of = all.map(make);
        for (m, s) in of.iter().zip(all) {
            if m.tris() < 60 || m.points().any(|p| !p.is_finite() || p.length() > 0.75) {
                return Err(format!("gear: the {name} ({s:?}) is {} triangles, or bigger than his head", m.tris()));
            }
        }
        if name != "bulb" && of[0].tris() == of[2].tris() && of[0].points().zip(of[2].points()).all(|(a, b)| a == b) {
            return Err(format!("gear: a scuffed {name} is a gold one in another colour"));
        }
    }
    let mut worn = Worn::default();
    let mut last = 0;
    for (world, _) in PLATES {
        worn = match crate::content::journey::fight(world) {
            Some(f) => Worn { parts: worn.parts.with(f.part, Shine::Scuffed), ..worn },
            None => {
                let mut c = crate::save::Counters::default();
                for (w, _) in PLATES {
                    c.beaten.insert(w, 1);
                    c.doors.insert(w, 1);
                }
                Worn { parts: crate::worn::Parts::earned(&c), ..worn }
            }
        };
        let m = painted(worn);
        if m.tris() <= last {
            return Err(format!("gear: nothing is painted on the shell for {world:?}"));
        }
        last = m.tris();
        // paint lies on the shell and faces away from it
        if m.points().any(|p| (p - SHELL_AT).length() > 0.52 || p.z < SHELL_AT.z) {
            return Err(format!("gear: the paint for {world:?} is not on the shell"));
        }
    }
    Ok(())
}
