//! The three of Brrrr-9, in pieces, in metres: a drinks machine that keeps goal, a snowman, and the
//! machine that has kept this ice for forty years. Where the pieces are is `bosses::rig::ice`'s.

use super::*;

const SNOW: Color = rgb(0.95, 0.98, 1.0);
const CORAL: Color = rgb(1.0, 0.42, 0.36);
const NAVY: Color = rgb(0.13, 0.20, 0.33);
const CREAM: Color = rgb(0.96, 0.94, 0.87);
const CHROME: Color = rgb(0.80, 0.87, 0.94);
const COAL: Color = rgb(0.055, 0.055, 0.075);

/// Letters off the scoreboard, laid on something: `at` is the middle of the word, `out` the way it
/// looks, `cell` a bulb of it (m).
fn word(m: &mut MeshData, text: &str, p: Vec3, out: Vec3, cell: f32, color: Color) {
    let mut t = MeshData::new();
    crate::worlds::brrrr9::stuff::say(&mut t, text, Vec2::ZERO, cell, 0.0, color);
    let q = Quat::from_rotation_arc(Vec3::Z, out.normalize());
    m.append(&t, at(p).with_rotation(q));
}

/// THE GOALIE.
pub(crate) mod keeper {
    use super::*;

    pub const BOX: usize = 0;
    /// The glove (its left) and the blocker with the stick (its right).
    pub const HAND: [usize; 2] = [1, 2];
    pub const PAD: [usize; 2] = [3, 4];
    pub const MASK: usize = 5;

    pub const SHOULDER: Vec3 = Vec3::new(1.06, 2.50, -0.18);
    pub const HIP: Vec3 = Vec3::new(0.56, 1.38, -0.30);
    pub const BROW: Vec3 = Vec3::new(0.0, 3.36, -0.86);

    const TEAL: Color = rgb(0.13, 0.62, 0.74);

    pub fn pieces() -> Vec<MeshData> {
        let mut all: Vec<MeshData> = (0..6).map(|_| MeshData::new()).collect();
        cupboard(&mut all[BOX]);
        mitt(&mut all[HAND[0]]);
        blocker(&mut all[HAND[1]]);
        pad(&mut all[PAD[0]], -1.0);
        pad(&mut all[PAD[1]], 1.0);
        mask(&mut all[MASK]);
        all
    }

    fn cupboard(m: &mut MeshData) {
        // a cupboard with round shoulders, about a metre up on its two legs
        pillow(m, v(0.0, 2.32, 0.0), v(1.06, 1.42, 0.80), 5.0, TEAL);
        // the band somebody gave it: HOME
        pillow(m, v(0.0, 1.18, 0.0), v(1.12, 0.20, 0.86), 6.0, CORAL);
        shade(m, 0);
        // its window, lit from inside, and what is in it, in rows
        let front = -0.835;
        let mark = m.mark();
        plate(m, v(-0.20, 2.32, front), 1.24, 1.56, rgb(0.78, 0.97, 1.0));
        as_part(m, mark, Part::Own, 1);
        for (row, y) in [1.70f32, 2.10, 2.50].into_iter().enumerate() {
            plate(m, v(-0.20, y - 0.165, front - 0.02), 1.24, 0.045, NAVY);
            for i in 0..5 {
                let x = -0.20 - 0.46 + 0.23 * i as f32;
                let c = [CORAL, rgb(1.0, 0.80, 0.28), rgb(0.42, 0.84, 0.52), rgb(0.62, 0.52, 0.94)][(i + row * 2) % 4];
                // (three of them are sold out)
                if (i * 7 + row * 5) % 11 == 3 {
                    continue;
                }
                turned(m, v(x, y - 0.14, front - 0.055), Vec3::Y, &[(0.0, 0.0), (0.075, 0.01), (0.082, 0.05), (0.082, 0.23), (0.062, 0.26), (0.0, 0.26)], 8, c);
                turned(m, v(x, y - 0.14, front - 0.055), Vec3::Y, &[(0.085, 0.10), (0.085, 0.17)], 8, SNOW);
            }
        }
        for (x, y, w, h) in [(-0.20f32, 3.13f32, 1.40f32, 0.09f32), (-0.20, 1.51, 1.40, 0.09), (-0.87, 2.32, 0.09, 1.70), (0.47, 2.32, 0.09, 1.70)] {
            m.add_box(v(w, h, 0.12), at(v(x, y, front)), CHROME);
        }
        // the slot, the buttons, and a note that has been there for years
        m.add_box(v(0.30, 1.24, 0.06), at(v(0.72, 2.40, front)), NAVY);
        for i in 0..4 {
            turned(m, v(0.72, 2.84 - 0.17 * i as f32, front - 0.02), Vec3::NEG_Z, &[(0.055, 0.0), (0.055, 0.05), (0.0, 0.06)], 8, if i == 0 { CORAL } else { SNOW });
        }
        m.add_box(v(0.16, 0.05, 0.04), at(v(0.72, 2.08, front - 0.03)), CHROME);
        let mark = m.mark();
        plate(m, v(0.70, 1.86, front - 0.05), 0.26, 0.20, rgb(1.0, 0.95, 0.62));
        m.carry_since(mark, |p| Quat::from_rotation_z(0.10) * (p - v(0.70, 1.86, 0.0)) + v(0.70, 1.86, 0.0));
        // the hatch it all comes out of: a mouth, as it turns out
        let mark = m.mark();
        pillow(m, v(0.0, 1.33, front - 0.02), v(0.46, 0.12, 0.06), 4.0, COAL);
        as_part(m, mark, Part::Hole, 0);
        // cooling fins at the back, and the lead it was plugged in with
        for i in 0..6 {
            m.add_box(v(1.5, 0.06, 0.10), at(v(0.0, 1.6 + 0.26 * i as f32, 0.84)), NAVY);
        }
        m.add_tube(&[v(0.55, 1.4, 0.80), v(0.75, 1.0, 1.15), v(0.60, 0.46, 1.30), v(0.95, 0.24, 1.70)], &[0.05, 0.05, 0.05, 0.05], 6, Transform::IDENTITY, RUBBER);
        m.add_box(v(0.16, 0.12, 0.20), at(v(1.00, 0.22, 1.80)), RUBBER);
        // COLD
        word(m, "COLD", v(-0.20, 2.92, front - 0.03), Vec3::NEG_Z, 0.042, rgb(0.05, 0.30, 0.44));
    }

    /// A sleeve, from the shoulder; the hand is out in front of it.
    fn arm(m: &mut MeshData, s: f32, hand: Vec3) {
        ball(m, Vec3::ZERO, Vec3::splat(0.27), 9, 5, CORAL);
        let mid = hand * 0.5 + v(0.24 * s, -0.16, 0.0);
        m.add_tube(&[Vec3::ZERO, mid, hand], &[0.22, 0.20, 0.17], 9, Transform::IDENTITY, SNOW);
        for k in [0.32f32, 0.66] {
            let p = if k < 0.5 { mid * (k * 2.0) } else { mid.lerp(hand, k * 2.0 - 1.0) };
            let d = if k < 0.5 { mid } else { hand - mid };
            turned(m, p - d.normalize() * 0.05, d, &[(0.225, 0.0), (0.225, 0.10)], 9, CORAL);
        }
    }

    pub const GLOVE_AT: Vec3 = Vec3::new(-0.34, -0.42, -0.78);

    fn mitt(m: &mut MeshData) {
        arm(m, -1.0, GLOVE_AT);
        // a catching glove, open to whatever may come: a thumb, a great flap, and lacing between
        let c = GLOVE_AT + v(-0.06, 0.14, -0.10);
        let mark = m.mark();
        turned(m, c + v(0.0, 0.0, 0.08), v(0.10, 0.20, -1.0), &[(0.20, -0.10), (0.46, 0.0), (0.58, 0.16), (0.52, 0.24), (0.36, 0.12), (0.0, 0.08)], 16, rgb(0.72, 0.40, 0.24));
        m.carry_since(mark, |p| c + (p - c) * v(1.0, 1.16, 1.0));
        for i in 0..5 {
            let a = -0.7 + 0.35 * i as f32;
            rod(m, c + v(a.sin() * 0.30, 0.20 + a.cos() * 0.22, -0.10), c + v(a.sin() * 0.50, 0.24 + a.cos() * 0.44, -0.14), 0.035, 0.03, 5, CREAM);
        }
        m.add_box(v(0.62, 0.24, 0.30), at(c + v(0.02, -0.50, 0.06)), SNOW);
        shade(m, 0);
    }

    pub const BLOCKER_AT: Vec3 = Vec3::new(0.30, -0.66, -0.72);

    fn blocker(m: &mut MeshData) {
        arm(m, 1.0, BLOCKER_AT);
        let c = BLOCKER_AT + v(0.04, 0.10, -0.16);
        pillow(m, c, v(0.34, 0.52, 0.09), 5.0, SNOW);
        pillow(m, c - v(0.0, 0.0, 0.02), v(0.24, 0.09, 0.10), 5.0, CORAL);
        pillow(m, c - v(0.0, 0.26, 0.02), v(0.24, 0.05, 0.10), 5.0, NAVY);
        // the stick: a shaft, a paddle, a blade flat on the ice (his shoulder is two and a half up)
        let foot = v(-0.36, -2.13, -0.92);
        let top = c + v(0.10, 0.66, 0.06);
        let wood = rgb(0.80, 0.56, 0.34);
        rod(m, top, foot, 0.055, 0.055, 6, wood);
        rod(m, c.lerp(foot, 0.30), foot, 0.055, 0.11, 6, SNOW);
        m.add_box(v(1.05, 0.22, 0.09), at(foot + v(-0.44, 0.02, -0.02)), SNOW);
        m.add_box(v(0.46, 0.225, 0.10), at(foot + v(-0.62, 0.02, -0.02)), RUBBER);
        shade(m, 0);
    }

    fn pad(m: &mut MeshData, s: f32) {
        // from the hip down: the pad, wider than any leg, and a skate under it
        rod(m, v(0.0, 0.05, 0.10), v(0.0, -0.95, 0.06), 0.22, 0.20, 8, NAVY);
        pillow(m, v(0.04 * s, -0.46, -0.16), v(0.44, 0.66, 0.17), 4.0, SNOW);
        pillow(m, v(0.04 * s, 0.18, -0.10), v(0.36, 0.20, 0.17), 4.0, SNOW);
        for (y, c) in [(-0.10f32, CORAL), (-0.32, TEAL), (-0.80, CORAL)] {
            pillow(m, v(0.04 * s, y, -0.20), v(0.425, 0.075, 0.155), 5.0, c);
        }
        pillow(m, v(0.0, -1.04, -0.16), v(0.24, 0.12, 0.40), 3.0, NAVY);
        m.add_box(v(0.06, 0.12, 0.82), at(v(0.0, -1.20, -0.14)), CHROME);
        shade(m, 0);
    }

    fn mask(m: &mut MeshData) {
        // two eyes over the edge of the cupboard, behind a cage
        for s in [-1.0f32, 1.0] {
            eye(m, v(0.30 * s, 0.0, 0.02), v(0.10 * s, 0.04, -1.0), 0.23, SNOW);
        }
        let mark = m.mark();
        // the shell of it, over the top and down both sides
        m.add_patch(
            14,
            4,
            |u, w| {
                let a = (u - 0.5) * PI * 1.15;
                let deep = 0.10 + 0.95 * w;
                v(-a.sin() * (0.76 - 0.06 * w), 0.10 + a.cos().max(-0.25) * (0.46 + 0.10 * w), -0.34 + deep)
            },
            Transform::IDENTITY,
            SNOW,
        );
        m.add_patch(
            14,
            1,
            |u, w| {
                let a = (0.5 - u) * PI * 1.15;
                v(-a.sin() * (0.76 - 0.05 * w), 0.10 + a.cos().max(-0.25) * (0.46 - 0.05 * w), -0.24)
            },
            Transform::IDENTITY,
            CORAL,
        );
        shade(m, mark);
        // a star on its forehead: player of the month, some month
        let star: Vec<Vec2> = (0..10).map(|i| Vec2::from_angle(i as f32 / 10.0 * TAU + PI * 0.5) * if i % 2 == 0 { 0.17 } else { 0.075 }).collect();
        m.add_extrude(&star, 0.05, 0.012, at(v(0.0, 0.62, 0.02)), CORAL);
        let wire_ = |m: &mut MeshData, path: &[Vec3]| wire(m, path, 0.026, 0.026, 5, CHROME);
        for y in [-0.26f32, 0.02, 0.28] {
            let path: Vec<Vec3> = (0..=8).map(|i| { let x = -0.72 + 0.18 * i as f32; v(x, y, -0.36 - 0.20 * (1.0 - (x / 0.75).powi(2))) }).collect();
            wire_(m, &path);
        }
        for x in [-0.56f32, 0.0, 0.56] {
            let path: Vec<Vec3> = (0..=5).map(|i| { let y = -0.42 + 0.18 * i as f32; v(x, y, -0.36 - 0.20 * (1.0 - (x / 0.75).powi(2))) }).collect();
            wire_(m, &path);
        }
    }
}

/// THE SNOWMAN.
pub(crate) mod snowman {
    use super::*;

    pub const FOOT: usize = 0;
    pub const BODY: usize = 1;
    pub const ARM: [usize; 2] = [2, 3];
    pub const HEAD: usize = 4;

    /// How big his balls are, and where the middle of each is when he stands.
    pub const R: (f32, f32) = (1.12, 0.82);
    pub const AT: (f32, f32) = (0.96, 2.28);
    pub const SHOULDER: Vec3 = Vec3::new(0.74, 0.22, 0.0);
    /// Where his neck is over the middle one.
    pub const NECK: f32 = 0.72;

    pub fn pieces() -> Vec<MeshData> {
        let mut all: Vec<MeshData> = (0..5).map(|_| MeshData::new()).collect();
        lump(&mut all[FOOT], R.0, 5);
        middle(&mut all[BODY]);
        twig(&mut all[ARM[0]], -1.0);
        twig(&mut all[ARM[1]], 1.0);
        head(&mut all[HEAD]);
        all
    }

    /// A ball somebody has rolled: nearly round, with a seam where it took up the last of the snow.
    fn lump(m: &mut MeshData, r: f32, seed: u32) {
        let mark = m.mark();
        m.add_sphere(r, 3, Transform::IDENTITY, SNOW);
        let s = seed as f32 * 1.7;
        m.deform_since(mark, |p| {
            let n = p / r;
            let k = (n.x * 3.1 + s).sin() * (n.y * 2.7 - s).cos() * 0.035 + (n.z * 6.3 + n.x * 5.0 + s).sin() * 0.016;
            p * (1.0 + k)
        });
        shade(m, mark);
    }

    fn middle(m: &mut MeshData) {
        lump(m, R.1, 9);
        for (i, y) in [0.30f32, 0.02, -0.28].into_iter().enumerate() {
            let z = -(R.1 * R.1 - y * y).sqrt() * 0.99;
            ball(m, v(0.02 * (i as f32 - 1.0), y, z), v(0.085, 0.085, 0.05), 6, 3, COAL);
        }
        // the scarf of whoever built him
        let mark = m.mark();
        sheet(m, 20, 4, |u, w| {
            let a = u * TAU;
            let r = 0.50 + 0.13 * (w * PI).sin();
            v(a.sin() * r, 0.52 + 0.26 * w + 0.03 * (a * 3.0).sin(), -a.cos() * r)
        }, CORAL);
        shade(m, mark);
        m.set_limb(LimbTag::Sway, v(0.34, 0.58, -0.44));
        m.add_tube(&[v(0.34, 0.60, -0.46), v(0.44, 0.24, -0.72), v(0.46, -0.16, -0.76), v(0.44, -0.44, -0.70)], &[0.13, 0.15, 0.16, 0.15], 6, Transform::IDENTITY, CORAL);
        m.set_limb(LimbTag::Body, Vec3::ZERO);
    }

    fn twig(m: &mut MeshData, s: f32) {
        let wood = rgb(0.34, 0.22, 0.17);
        // out to the side and a little forward; four fingers
        let (elbow, hand) = (v(0.52 * s, 0.10, -0.22), v(1.12 * s, 0.34, -0.52));
        wire(m, &[v(-0.16 * s, -0.04, 0.02), elbow, hand], 0.080, 0.050, 6, wood);
        for (i, d) in [v(0.30, 0.26, 0.02), v(0.38, 0.06, -0.18), v(0.22, -0.10, -0.30), v(0.02, 0.30, -0.18)].into_iter().enumerate() {
            let d = v(d.x * s, d.y, d.z) * (1.0 - 0.08 * i as f32);
            wire(m, &[hand - d * 0.1, hand + d * 0.6 + Vec3::Y * 0.03, hand + d], 0.040, 0.016, 5, wood);
        }
        // a mitten that was put on one of them
        if s < 0.0 {
            ball(m, hand + v(-0.06, 0.02, -0.03), v(0.16, 0.19, 0.14), 8, 5, CORAL);
        }
        shade(m, 0);
    }

    /// A metre round, about its middle: how large it is is the fight's to say.
    fn head(m: &mut MeshData) {
        lump(m, 1.0, 3);
        for s in [-1.0f32, 1.0] {
            // coal; and a light in it that nobody put there
            ball(m, v(0.36 * s, 0.24, -0.88), v(0.165, 0.175, 0.10), 8, 5, COAL);
            disc(m, v(0.36 * s, 0.24, -0.975), Vec3::NEG_Z, 0.085, 0.02, 10, Part::Own, 0, rgb(0.45, 0.92, 1.0));
        }
        // eyebrows, for how he feels about all this
        for s in [-1.0f32, 1.0] {
            wire(m, &[v(0.62 * s, 0.56, -0.70), v(0.40 * s, 0.52, -0.88), v(0.16 * s, 0.42, -0.95)], 0.036, 0.05, 5, rgb(0.30, 0.20, 0.16));
        }
        spike(m, v(0.0, 0.02, -0.90), v(0.06, -0.06, -1.0), 0.16, 1.0, 9, rgb(1.0, 0.55, 0.18));
        for i in 0..7 {
            let a = (i as f32 - 3.0) * 0.23;
            let n = v(a.sin() * 0.88, -0.40 - 0.16 * a.cos(), -a.cos()).normalize();
            ball(m, n * 0.985, v(0.075, 0.070, 0.05), 6, 3, COAL);
        }
        // a bucket
        let mark = m.mark();
        turned(m, v(0.10, 0.74, 0.08), v(0.24, 1.0, 0.16), &[(0.66, 0.0), (0.70, 0.02), (0.68, 0.08), (0.62, 0.10), (0.50, 0.66), (0.0, 0.66)], 16, rgb(0.44, 0.62, 0.76));
        turned(m, v(0.10, 0.74, 0.08) + v(0.24, 1.0, 0.16).normalize() * 0.30, v(0.24, 1.0, 0.16), &[(0.60, 0.0), (0.585, 0.08)], 16, CHROME);
        wire(m, &[v(-0.46, 0.90, -0.06), v(-0.62, 0.62, -0.30), v(-0.52, 0.42, -0.58)], 0.022, 0.022, 5, CHROME);
        shade(m, mark);
    }
}

/// THE RESURFACER.
pub(crate) mod machine {
    use super::*;

    pub const HULL: usize = 0;
    /// The tank for the snow, that its face is on. It tips over its front edge.
    pub const TANK: usize = 1;
    pub const WHEEL: [usize; 4] = [2, 3, 4, 5];
    pub const SLED: usize = 6;
    pub const COUNT: usize = 7;

    /// What the tank turns about, and where the wheels are (its left front, right front, left back,
    /// right back).
    pub const HINGE: Vec3 = Vec3::new(0.0, 1.18, -2.45);
    pub const AXLE: (f32, f32, f32) = (1.22, 0.62, 1.55);
    pub const SLED_AT: Vec3 = Vec3::new(0.0, 0.62, 2.30);
    /// Its two headlamps, from the hinge.
    pub const LAMP: Vec3 = Vec3::new(0.74, 0.98, -0.34);

    pub fn pieces() -> Vec<MeshData> {
        let mut all: Vec<MeshData> = (0..COUNT).map(|_| MeshData::new()).collect();
        hull(&mut all[HULL]);
        tank(&mut all[TANK]);
        for (i, w) in WHEEL.into_iter().enumerate() {
            wheel(&mut all[w], if i % 2 == 0 { -1.0 } else { 1.0 });
        }
        sled(&mut all[SLED]);
        all
    }

    /// A shape seen from the side (z, y), as wide as it says, on both sides alike.
    fn slab(m: &mut MeshData, side: &[(f32, f32)], wide: f32, bevel: f32, color: Color) {
        let outline: Vec<Vec2> = side.iter().map(|(z, y)| Vec2::new(*z, *y)).collect();
        // (extruded along z, and turned so that its length lies along -Z)
        m.add_extrude(&outline, wide, bevel, Transform::from_rotation(Quat::from_rotation_y(-PI * 0.5)), color);
    }

    fn hull(m: &mut MeshData) {
        // under it, in the dark
        slab(m, &[(-2.30, 0.55), (2.25, 0.55), (2.25, 1.12), (-2.30, 1.12)], 2.05, 0.06, NAVY);
        // the back half: the water, and somebody's place on top of it
        slab(m, &[(0.35, 1.05), (2.45, 1.05), (2.55, 1.50), (2.42, 2.30), (0.55, 2.42), (0.35, 2.30)], 2.42, 0.14, CREAM);
        shade(m, 0);
        for s in [-1.0f32, 1.0] {
            m.add_box(v(0.05, 0.20, 2.04), at(v(1.25 * s, 1.72, 1.44)), CORAL);
            m.add_box(v(0.05, 0.08, 2.04), at(v(1.25 * s, 1.52, 1.44)), rgb(0.16, 0.66, 0.78));
        }
        // a seat with nobody in it. His cap is on it, his scarf is over the back; forty years
        let mark = m.mark();
        pillow(m, v(0.0, 2.52, 1.62), v(0.46, 0.12, 0.42), 4.0, NAVY);
        pillow(m, v(0.0, 3.02, 2.06), v(0.44, 0.48, 0.11), 4.0, NAVY);
        turned(m, v(0.04, 2.64, 1.58), v(0.1, 1.0, 0.0), &[(0.30, 0.0), (0.29, 0.12), (0.20, 0.22), (0.0, 0.25)], 12, CORAL);
        m.add_patch(8, 1, |u, w| { let a = (u - 0.5) * 2.0; v(0.04 - a.sin() * (0.28 + 0.22 * w), 2.66 - 0.05 * w, 1.58 - a.cos() * (0.28 + 0.24 * w)) }, Transform::IDENTITY, CORAL);
        m.add_patch(8, 1, |u, w| { let a = (0.5 - u) * 2.0; v(0.04 - a.sin() * (0.28 + 0.22 * w), 2.65 - 0.05 * w, 1.58 - a.cos() * (0.28 + 0.24 * w)) }, Transform::IDENTITY, tone(CORAL, 0.6));
        // the wheel, and a thermos
        rod(m, v(0.0, 2.36, 0.92), v(0.0, 2.92, 1.14), 0.05, 0.05, 6, CHROME);
        m.add_torus(0.32, 0.045, 14, 6, at(v(0.0, 2.94, 1.15)).with_rotation(Quat::from_rotation_x(0.42)), RUBBER);
        turned(m, v(0.72, 2.38, 1.30), Vec3::Y, &[(0.0, 0.0), (0.12, 0.0), (0.12, 0.34), (0.08, 0.38), (0.09, 0.40), (0.09, 0.50), (0.0, 0.52)], 9, CORAL);
        // two rails to hold on to, and the horn between them
        for s in [-1.0f32, 1.0] {
            wire(m, &[v(1.0 * s, 2.36, 2.30), v(1.0 * s, 3.05, 2.36), v(1.0 * s, 3.05, 1.35), v(1.0 * s, 2.40, 1.10)], 0.045, 0.045, 6, CHROME);
        }
        for (x, l) in [(-0.62f32, 0.62f32), (-0.80, 0.46)] {
            turned(m, v(x, 2.56, 0.86), Vec3::NEG_Z, &[(0.0, -0.10), (0.06, -0.08), (0.05, l * 0.5), (0.09, l * 0.85), (0.19, l), (0.15, l)], 10, BRASS);
        }
        // where its number is, and whose it is
        for s in [-1.0f32, 1.0] {
            word(m, "9", v(1.26 * s, 2.02, 2.10), Vec3::X * s, 0.050, CORAL);
        }
        shade(m, mark);
        // a lamp on a pole behind, that says it is at work
        rod(m, v(-1.0, 3.0, 2.34), v(-1.0, 3.42, 2.34), 0.03, 0.03, 5, CHROME);
        let mark = m.mark();
        turned(m, v(-1.0, 3.42, 2.34), Vec3::Y, &[(0.12, 0.0), (0.13, 0.12), (0.08, 0.22), (0.0, 0.24)], 9, rgb(1.0, 0.74, 0.30));
        as_part(m, mark, Part::Own, 1);
    }

    fn tank(m: &mut MeshData) {
        let mark = m.mark();
        // (from the hinge: front low and round, up and back)
        slab(m, &[(-0.10, -0.10), (2.72, -0.10), (2.72, 1.42), (2.50, 1.62), (0.62, 1.70), (0.10, 1.52), (-0.20, 1.10), (-0.30, 0.30)], 2.50, 0.16, CREAM);
        shade(m, mark);
        for s in [-1.0f32, 1.0] {
            m.add_box(v(0.05, 0.22, 2.44), at(v(1.29 * s, 0.56, 1.36)), CORAL);
            m.add_box(v(0.05, 0.08, 2.44), at(v(1.29 * s, 0.34, 1.36)), rgb(0.16, 0.66, 0.78));
            // (BRRRR, on both sides of it)
            word(m, "BRRRR-9", v(1.30 * s, 1.10, 1.42), Vec3::X * s, 0.052, NAVY);
        }
        // what it has shaved off so far looks out over the top
        let mark = m.mark();
        ball(m, v(0.10, 1.56, 1.50), v(0.98, 0.30, 0.94), 12, 5, SNOW);
        ball(m, v(-0.42, 1.62, 0.96), v(0.46, 0.24, 0.40), 9, 4, SNOW);
        shade(m, mark);
        // Its face. Two lamps, too far apart, and their lids; and a bumper that hangs down at both ends
        for s in [-1.0f32, 1.0] {
            let p = v(LAMP.x * s, LAMP.y, LAMP.z + 0.06);
            let out = v(0.08 * s, 0.05, -1.0).normalize();
            turned(m, p - out * 0.10, out, &[(0.40, -0.10), (0.48, 0.06), (0.50, 0.20), (0.42, 0.24)], 16, CHROME);
            eye(m, p + out * 0.06, out, 0.42, rgb(1.0, 0.97, 0.84));
        }
        let droop: Vec<Vec3> = (0..=10).map(|i| { let x = -1.18 + 0.236 * i as f32; v(x, 0.20 - 0.24 * (x / 1.18f32).powi(2), -0.50 + 0.12 * (x / 1.18f32).powi(2)) }).collect();
        wire(m, &droop, 0.095, 0.095, 7, CHROME);
        // (a grille, for the breath)
        for i in -3..=3 {
            let x = 0.13 * i as f32;
            m.add_box(v(0.045, 0.30, 0.05), at(v(x, 0.56, -0.36)), NAVY);
        }
        // a rosette: BEST ICE. It was the only one that entered
        let (p, out) = (v(0.0, 1.22, -0.20), v(0.0, 0.42, -1.0).normalize());
        turned(m, p, out, &[(0.21, 0.0), (0.21, 0.05), (0.13, 0.08), (0.0, 0.08)], 12, CORAL);
        turned(m, p + out * 0.05, out, &[(0.11, 0.0), (0.11, 0.05), (0.0, 0.06)], 10, rgb(1.0, 0.82, 0.36));
        for s in [-1.0f32, 1.0] {
            strip(m, &[(p + v(0.04 * s, -0.12, -0.03), Vec3::NEG_Z), (p + v(0.12 * s, -0.42, -0.09), Vec3::NEG_Z)], 0.10, CORAL);
        }
    }

    fn wheel(m: &mut MeshData, s: f32) {
        // about its own axle; studs all round it, or it would get nowhere here
        let mark = m.mark();
        turned(m, Vec3::X * -0.20, Vec3::X, &[(0.42, 0.0), (0.58, 0.03), (0.62, 0.10), (0.62, 0.30), (0.58, 0.37), (0.42, 0.40)], 20, RUBBER);
        turned(m, Vec3::X * 0.16 * s, Vec3::X * s, &[(0.42, 0.0), (0.38, 0.03), (0.16, 0.0), (0.14, 0.07), (0.0, 0.08)], 14, CORAL);
        for i in 0..5 {
            let a = i as f32 / 5.0 * TAU;
            ball(m, v(0.20 * s, a.cos() * 0.27, a.sin() * 0.27), Vec3::splat(0.045), 5, 3, CHROME);
        }
        shade(m, mark);
        for i in 0..14 {
            let a = i as f32 / 14.0 * TAU;
            for x in [-0.09f32, 0.09] {
                ball(m, v(x, a.cos() * 0.62, a.sin() * 0.62), Vec3::splat(0.030), 4, 2, CHROME);
            }
        }
    }

    /// What it is all about: a blade as wide as the machine, a drum of warm water, a towel.
    fn sled(m: &mut MeshData) {
        slab(m, &[(0.0, -0.40), (0.95, -0.40), (0.95, -0.05), (0.62, 0.22), (0.0, 0.22)], 2.86, 0.07, CHROME);
        for s in [-1.0f32, 1.0] {
            m.add_box(v(0.07, 0.66, 1.10), at(v(1.46 * s, -0.24, 0.46)), CORAL);
            wire(m, &[v(0.80 * s, 0.10, 0.10), v(0.80 * s, 0.55, -0.30), v(0.80 * s, 0.50, -0.62)], 0.06, 0.06, 6, NAVY);
        }
        // the towel drags behind
        let mark = m.mark();
        m.set_limb(LimbTag::Sway, v(0.0, -0.36, 0.98));
        m.add_patch(12, 3, |u, w| v(1.36 - 2.72 * u, -0.36 - 0.20 * (w * 2.0).min(1.0), 0.96 + 0.62 * w), Transform::IDENTITY, rgb(0.60, 0.86, 0.92));
        m.add_patch(12, 3, |u, w| v(-1.36 + 2.72 * u, -0.37 - 0.20 * (w * 2.0).min(1.0), 0.96 + 0.62 * w), Transform::IDENTITY, rgb(0.40, 0.66, 0.76));
        m.set_limb(LimbTag::Body, Vec3::ZERO);
        shade(m, mark);
    }
}
