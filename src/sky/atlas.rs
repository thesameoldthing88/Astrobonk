//! The two textures the painted worlds are made from, baked in code at boot (zero external
//! assets): a tiling block of painter's noise, and a map of the Earth.
//!
//! The noise is a 3D block on purpose. Everything we paint is a sphere — a planet's ground, the
//! sky, the Earth — and a sphere cut through a solid block has no seams, no poles and no visible
//! repeat, where a flat texture would need three fetches and a blend to hide all three.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Vec3;
use bevy::prelude::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Texels along each side of the noise block. Shaders know it too (they ease between texels).
pub const NOISE_SIZE: usize = 64;

fn hash(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = seed ^ 0x9E37_79B9;
    for v in [x, y, z] {
        h = (h ^ v as u32).wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
    }
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^ (h >> 16)
}

/// Gradient noise that repeats every `period` cells, about -1..1.
fn perlin(p: Vec3, period: i32, seed: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let c = i.as_ivec3();
    let corner = |dx: i32, dy: i32, dz: i32| {
        let h = hash((c.x + dx).rem_euclid(period), (c.y + dy).rem_euclid(period), (c.z + dz).rem_euclid(period), seed);
        let (x, y, z) = (f.x - dx as f32, f.y - dy as f32, f.z - dz as f32);
        // Perlin's twelve cube-edge gradients
        let (u, v) = match h % 12 {
            0..=3 => (x, y),
            4..=7 => (x, z),
            _ => (y, z),
        };
        (if h & 16 == 0 { u } else { -u }) + (if h & 32 == 0 { v } else { -v })
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    mix(
        mix(mix(corner(0, 0, 0), corner(1, 0, 0), w.x), mix(corner(0, 1, 0), corner(1, 1, 0), w.x), w.y),
        mix(mix(corner(0, 0, 1), corner(1, 0, 1), w.x), mix(corner(0, 1, 1), corner(1, 1, 1), w.x), w.y),
        w.z,
    )
}

/// `octaves` of `perlin` over a unit block, starting at `period` cells along a side.
fn fbm(p: Vec3, period: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut n) = (0.0, 1.0, period);
    for o in 0..octaves {
        sum += amp * perlin(p * n as f32, n, seed + o);
        amp *= 0.5;
        n *= 2;
    }
    sum
}

/// Distance to the nearest and second-nearest of one random point per cell, in cells.
fn cells(p: Vec3, period: i32, seed: u32) -> (f32, f32) {
    let c = p.floor().as_ivec3();
    let (mut a, mut b) = (9.0f32, 9.0f32);
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y, z) = (c.x + dx, c.y + dy, c.z + dz);
                let h = hash(x.rem_euclid(period), y.rem_euclid(period), z.rem_euclid(period), seed);
                let j = Vec3::new((h & 1023) as f32, (h >> 10 & 1023) as f32, (h >> 20 & 1023) as f32) / 1023.0;
                let d = Vec3::new(x as f32, y as f32, z as f32) + j - p;
                let d = d.length_squared();
                if d < a {
                    (a, b) = (d, a);
                } else if d < b {
                    b = d;
                }
            }
        }
    }
    (a.sqrt(), b.sqrt())
}

/// Spread a field evenly over 0..1 by rank, so a painter's threshold of 0.3 covers three
/// tenths of the canvas whatever the noise under it looks like.
fn equalize(v: &mut [f32]) {
    let mut sorted = v.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    let n = sorted.len().max(2) as f32 - 1.0;
    for x in v.iter_mut() {
        *x = sorted.partition_point(|s| s < x) as f32 / n;
    }
}

/// Run `f(row)` for every row on a few threads and lay the results end to end: boot-time
/// painting should not be something the player waits for.
fn rows<T: Send + Copy + Default>(n: usize, per_row: usize, f: impl Fn(usize, &mut [T]) + Sync) -> Vec<T> {
    let mut out = vec![T::default(); n * per_row];
    let hands = std::thread::available_parallelism().map(|p| p.get()).unwrap_or(2).clamp(1, 8);
    let band = n.div_ceil(hands);
    std::thread::scope(|s| {
        for (b, chunk) in out.chunks_mut(band * per_row).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (i, row) in chunk.chunks_mut(per_row).enumerate() {
                    f(b * band + i, row);
                }
            });
        }
    });
    out
}

/// The noise block, RGBA8 with a full mip chain, tiling in all three directions:
/// r = broad brush shapes, g = finer ones (both spread evenly over 0..1), b = round cells
/// (0 at a cell's heart), a = the seams between cells (0 on a seam).
pub fn noise_block() -> Image {
    const N: usize = NOISE_SIZE;
    let raw: Vec<[f32; 4]> = rows(N, N * N, |z, slab| {
        for (i, px) in slab.iter_mut().enumerate() {
            let p = Vec3::new((i % N) as f32, (i / N) as f32, z as f32) / N as f32;
            let (near, next) = cells(p * 7.0, 7, 51);
            *px = [fbm(p, 4, 3, 3), fbm(p, 9, 2, 17), near, next - near];
        }
    });
    let mut channel: [Vec<f32>; 4] = std::array::from_fn(|c| raw.iter().map(|v| v[c]).collect());
    equalize(&mut channel[0]);
    equalize(&mut channel[1]);
    let mut level: Vec<[f32; 4]> =
        (0..N * N * N).map(|i| [channel[0][i], channel[1][i], (channel[2][i] / 1.1).min(1.0), (channel[3][i] / 0.6).min(1.0)]).collect();

    let mut data = Vec::with_capacity(N * N * N * 5);
    let mut n = N;
    let mut mips = 0;
    loop {
        mips += 1;
        data.extend(level.iter().flat_map(|v| v.map(|c| (c * 255.0 + 0.5) as u8)));
        if n == 1 {
            break;
        }
        let half = n / 2;
        let at = |x: usize, y: usize, z: usize| level[(z * n + y) * n + x];
        let mut next = Vec::with_capacity(half * half * half);
        for z in 0..half {
            for y in 0..half {
                for x in 0..half {
                    let mut sum = [0.0f32; 4];
                    for k in 0..8 {
                        let v = at(2 * x + (k & 1), 2 * y + (k >> 1 & 1), 2 * z + (k >> 2));
                        for c in 0..4 {
                            sum[c] += v[c] / 8.0;
                        }
                    }
                    next.push(sum);
                }
            }
        }
        level = next;
        n = half;
    }
    let side = N as u32;
    let mut image = Image::new_uninit(
        Extent3d { width: side, height: side, depth_or_array_layers: side },
        TextureDimension::D3,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = mips;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        label: Some("noise_block".into()),
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..Default::default()
    });
    image
}

// ---------------------------------------------------------------- the Earth

const MAP_W: usize = 512;
const MAP_H: usize = 256;

/// The Earth as somebody homesick would draw it: every coast from memory, with a thick brush.
/// (longitude, latitude), degrees.
#[rustfmt::skip]
const LANDS: &[&[(f32, f32)]] = &[
    // Africa, Madagascar
    &[(-17.,21.),(-16.,28.),(-10.,31.),(-6.,36.),(3.,37.),(10.,37.),(11.,33.),(20.,31.),(25.,32.),(32.,31.),(35.,28.),(37.,21.),(43.,12.),(51.,12.),(48.,5.),(41.,-2.),(40.,-10.),(36.,-18.),(35.,-24.),(32.,-29.),(27.,-34.),(19.,-35.),(15.,-27.),(12.,-17.),(13.,-8.),(9.,-1.),(9.,4.),(4.,6.),(-4.,5.),(-8.,4.),(-13.,9.),(-17.,14.)],
    &[(49.,-12.),(50.,-16.),(47.,-25.),(44.,-22.),(44.,-17.)],
    // Europe and Asia in one long line
    &[(-9.,37.),(-9.,43.),(-1.,44.),(-4.,48.),(2.,51.),(8.,54.),(8.,57.),(11.,56.),(10.,54.),(20.,54.),(24.,59.),(29.,60.),(22.,60.),(21.,64.),(25.,66.),(18.,62.),(17.,58.),(13.,55.),(11.,59.),(5.,59.),(5.,62.),(14.,68.),(26.,71.),(40.,67.),(44.,68.),(60.,69.),(68.,73.),(80.,73.),(100.,77.),(112.,74.),(130.,72.),(150.,71.),(170.,70.),(180.,68.),(178.,63.),(163.,60.),(160.,54.),(156.,51.),(155.,58.),(142.,59.),(136.,54.),(141.,52.),(135.,44.),(128.,40.),(129.,35.),(126.,35.),(125.,39.),(118.,39.),(122.,37.),(120.,33.),(122.,29.),(117.,23.),(109.,21.),(106.,18.),(109.,13.),(105.,9.),(101.,13.),(100.,8.),(103.,2.),(100.,5.),(98.,10.),(97.,16.),(94.,16.),(91.,22.),(87.,21.),(80.,15.),(80.,10.),(77.,8.),(73.,16.),(72.,21.),(67.,25.),(57.,26.),(51.,28.),(48.,30.),(52.,24.),(56.,24.),(59.,22.),(55.,17.),(44.,12.),(39.,20.),(35.,28.),(35.,33.),(36.,36.),(28.,37.),(26.,40.),(29.,41.),(41.,41.),(38.,44.),(34.,45.),(30.,46.),(28.,43.),(23.,40.),(24.,37.),(21.,37.),(19.,42.),(13.,45.),(18.,40.),(16.,38.),(12.,42.),(9.,44.),(3.,43.),(0.,40.),(-2.,37.)],
    &[(-5.,50.),(1.,51.),(0.,53.),(-2.,56.),(-3.,58.5),(-6.,57.),(-4.,54.),(-5.,52.)],
    &[(-10.,52.),(-6.,52.),(-6.,55.),(-9.,54.)],
    &[(-24.,65.),(-22.,64.),(-14.,65.),(-16.,66.5),(-22.,66.)],
    // Japan, the islands
    &[(130.,31.),(132.,34.),(136.,34.),(140.,35.),(142.,39.),(141.,42.),(145.,43.),(142.,45.),(140.,42.),(139.,38.),(133.,35.5)],
    &[(95.,5.5),(99.,2.5),(104.,-2.),(106.,-6.),(102.,-4.),(98.,1.)],
    &[(105.,-6.),(114.,-7.),(114.,-8.5),(106.,-7.5)],
    &[(109.,1.5),(113.,3.5),(117.,7.),(119.,5.),(117.,0.),(115.,-4.),(110.,-2.5)],
    &[(131.,-1.),(135.,-3.5),(141.,-2.7),(147.,-6.),(150.,-10.5),(143.,-9.),(138.,-8.),(133.,-4.)],
    &[(121.,18.),(122.,14.),(125.,10.),(126.,7.),(122.,7.),(120.,14.)],
    // Australia, New Zealand
    &[(114.,-22.),(122.,-18.),(129.,-15.),(132.,-11.),(136.,-12.),(136.,-15.),(140.,-17.5),(142.,-11.),(146.,-19.),(153.,-26.),(150.,-37.),(144.,-38.5),(138.,-35.),(131.,-31.5),(124.,-33.),(115.,-34.5),(114.,-27.)],
    &[(145.,-41.),(148.,-41.),(147.,-43.5)],
    &[(173.,-35.),(178.,-38.),(175.,-41.5),(174.,-39.)],
    &[(173.,-41.),(171.,-44.),(169.,-46.5),(167.,-46.),(171.,-42.)],
    // North America, its islands, Greenland
    &[(-168.,66.),(-162.,70.),(-156.,71.),(-140.,70.),(-128.,70.),(-115.,68.),(-108.,68.),(-95.,67.),(-94.,72.),(-85.,69.),(-81.,67.),(-87.,64.),(-94.,60.),(-92.,57.),(-82.,55.),(-82.,52.),(-79.,51.),(-78.,55.),(-77.,60.),(-78.,62.5),(-72.,61.),(-65.,59.),(-61.,56.),(-56.,52.),(-60.,50.),(-66.,50.),(-65.,47.),(-61.,46.),(-66.,44.),(-70.,43.5),(-70.,41.5),(-74.,40.),(-76.,35.),(-81.,31.),(-80.,26.),(-82.,28.),(-84.,30.),(-90.,29.5),(-97.,27.),(-97.,22.),(-95.,18.5),(-91.,18.5),(-90.,21.),(-87.,21.),(-88.,16.),(-83.,15.),(-83.,10.),(-78.,9.),(-80.,7.5),(-85.,10.),(-92.,14.5),(-102.,18.),(-106.,23.),(-112.,29.),(-114.5,31.),(-110.,24.),(-115.,29.),(-117.,32.5),(-121.,35.),(-124.,40.),(-124.,47.),(-130.,54.),(-140.,60.),(-150.,60.),(-158.,57.),(-164.,55.),(-158.,59.),(-165.,61.),(-162.,64.)],
    &[(-90.,73.),(-80.,73.),(-68.,69.),(-64.,65.),(-72.,63.5),(-78.,66.),(-88.,70.)],
    &[(-117.,72.),(-105.,73.),(-102.,69.),(-115.,69.)],
    &[(-90.,77.),(-80.,83.),(-63.,82.5),(-78.,77.)],
    &[(-73.,78.),(-60.,82.),(-35.,83.5),(-20.,80.),(-20.,73.),(-30.,68.),(-42.,61.),(-50.,62.),(-54.,68.),(-58.,75.)],
    &[(-85.,22.),(-80.,23.),(-75.,20.5),(-78.,20.),(-82.,22.)],
    &[(-74.,19.8),(-69.,19.),(-71.,18.),(-74.,18.3)],
    // South America
    &[(-78.,8.),(-72.,12.),(-62.,10.5),(-52.,5.),(-50.,0.),(-44.,-2.5),(-35.,-6.),(-39.,-14.),(-41.,-22.),(-48.,-26.),(-53.,-33.),(-57.,-37.),(-62.,-39.),(-65.,-43.),(-67.,-48.),(-69.,-52.),(-67.,-55.),(-73.,-52.),(-75.,-45.),(-73.,-38.),(-71.,-30.),(-70.,-19.),(-76.,-14.),(-81.,-5.),(-80.,0.),(-78.,3.)],
    // Antarctica
    &[(-180.,-78.),(-150.,-76.),(-120.,-73.),(-100.,-72.),(-75.,-72.),(-62.,-64.),(-60.,-73.),(-40.,-78.),(-20.,-73.),(0.,-70.),(30.,-69.),(60.,-67.),(90.,-66.),(120.,-67.),(150.,-69.),(170.,-72.),(180.,-78.),(180.,-90.),(-180.,-90.)],
];

/// What the land is like: (longitude, latitude, reach east-west, reach north-south, dryness).
/// Dryness runs forest 0 .. grass .. sand .. ice 1, and the shader cuts it into four paints.
#[rustfmt::skip]
const CLIMATE: &[(f32, f32, f32, f32, f32)] = &[
    (8., 23., 26., 9., 0.68), (47., 24., 11., 10., 0.68), (20., -24., 8., 8., 0.62), (60., 37., 17., 8., 0.62),
    (100., 42., 17., 6., 0.64), (133., -25., 14., 9., 0.68), (-69., -24., 4., 13., 0.64), (-68., -45., 5., 8., 0.60),
    (-110., 33., 10., 9., 0.63), (-62., -5., 15., 10., 0.06), (20., 0., 11., 8., 0.08), (110., 10., 18., 14., 0.10),
    (100., 60., 48., 6., 0.18), (-95., 53., 30., 6., 0.18), (-82., 38., 9., 8., 0.22), (12., 50., 18., 8., 0.36),
    (78., 20., 9., 9., 0.42), (-42., 74., 16., 12., 1.0), (-85., 77., 24., 6., 0.95),
];

/// Weather worth looking at: (longitude, latitude, reach in degrees, turns). Each one winds the
/// clouds around itself.
const STORMS: &[(f32, f32, f32, f32)] =
    &[(-45.0, 24.0, 13.0, 4.6), (-22.0, 52.0, 17.0, 3.4), (150.0, 18.0, 13.0, 4.4), (-140.0, 40.0, 18.0, 3.2), (-20.0, -42.0, 19.0, -3.4), (85.0, -20.0, 14.0, -4.4), (165.0, -48.0, 18.0, -3.2)];

fn on_globe(lon: f32, lat: f32) -> Vec3 {
    let (lon, lat) = (lon.to_radians(), lat.to_radians());
    Vec3::new(lat.cos() * lon.cos(), lat.sin(), -lat.cos() * lon.sin())
}

/// Average `v` over `reach` degrees each way. East-west the brush widens toward the poles,
/// where the map's columns crowd together.
fn blur(v: &[f32], reach: f32) -> Vec<f32> {
    let px = MAP_W as f32 / 360.0;
    let mut out = v.to_vec();
    for _ in 0..2 {
        let across: Vec<f32> = rows(MAP_H, MAP_W, |y, row| {
            let lat = 90.0 - (y as f32 + 0.5) * 180.0 / MAP_H as f32;
            let r = ((reach * px / lat.to_radians().cos().max(0.08)).round() as usize).clamp(1, MAP_W / 4);
            let src = &out[y * MAP_W..(y + 1) * MAP_W];
            let mut sum: f32 = (0..=2 * r).map(|k| src[(k + MAP_W - r) % MAP_W]).sum();
            for (x, d) in row.iter_mut().enumerate() {
                *d = sum / (2 * r + 1) as f32;
                sum += src[(x + r + 1) % MAP_W] - src[(x + MAP_W - r) % MAP_W];
            }
        });
        let r = (reach * px).round().max(1.0) as i32;
        out = rows(MAP_H, MAP_W, |y, row| {
            for (x, d) in row.iter_mut().enumerate() {
                let sum: f32 = (-r..=r).map(|k| across[(y as i32 + k).clamp(0, MAP_H as i32 - 1) as usize * MAP_W + x]).sum();
                *d = sum / (2 * r + 1) as f32;
            }
        });
    }
    out
}

/// The Earth's map, longitude across and latitude down: r = land (0.5 at the coast, falling
/// off slowly out to sea), g = dryness, b = cloud, a = loose brushwork for the open sea.
pub fn earth_map() -> Image {
    let p_of = |x: f32, y: f32| on_globe((x + 0.5) * 360.0 / MAP_W as f32 - 180.0, 90.0 - (y + 0.5) * 180.0 / MAP_H as f32);

    // the coasts, wobbled a little so no edge is ruler-straight
    let inside = |lon: f32, lat: f32| {
        LANDS.iter().any(|poly| {
            let mut odd = false;
            for (i, a) in poly.iter().enumerate() {
                let b = poly[(i + 1) % poly.len()];
                if (a.1 > lat) != (b.1 > lat) && lon < (b.0 - a.0) * (lat - a.1) / (b.1 - a.1) + a.0 {
                    odd = !odd;
                }
            }
            odd
        })
    };
    let land: Vec<f32> = rows(MAP_H, MAP_W, |y, row| {
        for (x, d) in row.iter_mut().enumerate() {
            let p = p_of(x as f32, y as f32);
            let wob = |s| fbm(p * 0.5 + 0.5, 9, 2, s) * 2.6;
            let lon = (x as f32 + 0.5) * 360.0 / MAP_W as f32 - 180.0 + wob(71);
            let lat = 90.0 - (y as f32 + 0.5) * 180.0 / MAP_H as f32 + wob(83);
            *d = f32::from(u8::from(inside(lon, lat)));
        }
    });
    let (tight, wide) = (blur(&land, 0.7), blur(&land, 4.5));

    let mut cloud: Vec<f32> = rows(MAP_H, MAP_W, |y, row| {
        for (x, d) in row.iter_mut().enumerate() {
            let mut p = p_of(x as f32, y as f32);
            for &(lon, lat, reach, turns) in STORMS {
                let eye = on_globe(lon, lat);
                let far = p.angle_between(eye).to_degrees() / reach;
                if far < 3.0 {
                    p = bevy::math::Quat::from_axis_angle(eye, turns * (-far * far * 1.4).exp()) * p;
                }
            }
            // drawn out along the lines of latitude, the way weather runs
            let s = Vec3::new(p.x, p.y * 2.3, p.z) * 0.42 + 0.5;
            let bend = Vec3::new(perlin(s * 5.0, 64, 91), perlin(s * 5.0, 64, 92), perlin(s * 5.0, 64, 93)) * 0.07;
            *d = fbm(s + bend, 5, 4, 97);
        }
    });
    equalize(&mut cloud);

    let data = rows(MAP_H, MAP_W, |y, row: &mut [[u8; 4]]| {
        let lat = 90.0 - (y as f32 + 0.5) * 180.0 / MAP_H as f32;
        for (x, px) in row.iter_mut().enumerate() {
            let i = y * MAP_W + x;
            let lon = (x as f32 + 0.5) * 360.0 / MAP_W as f32 - 180.0;
            let p = p_of(x as f32, y as f32);
            let mut dry = 0.34 + ((lat.abs() - 58.0) / 14.0).clamp(0.0, 1.0) * 0.6;
            for &(clon, clat, rx, ry, v) in CLIMATE {
                let (dx, dy) = ((lon - clon) / rx, (lat - clat) / ry);
                let w = (-(dx * dx + dy * dy) * 0.9).exp();
                dry += (v - dry) * w;
            }
            dry += 0.16 * fbm(p * 0.5 + 0.5, 8, 2, 101);
            let brush = 0.5 + 0.5 * fbm(p * 0.5 + 0.5, 6, 3, 113);
            let out = [0.5 * tight[i] + 0.5 * wide[i], dry, cloud[i], brush];
            *px = out.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    });
    let mut image = Image::new(
        Extent3d { width: MAP_W as u32, height: MAP_H as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data.concat(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        label: Some("earth_map".into()),
        address_mode_u: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..Default::default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The block repeats without a seam: a texel past the edge is the first one again.
    #[test]
    fn noise_tiles() {
        for i in 0..40 {
            let p = Vec3::new(i as f32 * 0.173, i as f32 * 0.419, i as f32 * 0.071).fract_gl();
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                assert!((fbm(p, 4, 3, 3) - fbm(p + axis, 4, 3, 3)).abs() < 1e-3);
                assert!((cells(p * 7.0, 7, 51).0 - cells((p + axis) * 7.0, 7, 51).0).abs() < 1e-3);
            }
        }
    }

    /// The map holds the places a homesick astronaut would look for.
    #[test]
    fn earth_has_the_right_dry_land() {
        let img = earth_map();
        let data = img.data.expect("painted");
        let land = |lon: f32, lat: f32| {
            let x = ((lon + 180.0) / 360.0 * MAP_W as f32) as usize;
            let y = ((90.0 - lat) / 180.0 * MAP_H as f32) as usize;
            data[(y * MAP_W + x) * 4] > 128
        };
        for (lon, lat) in [(20.0, 10.0), (-100.0, 45.0), (-60.0, -10.0), (100.0, 60.0), (134.0, -25.0), (0.0, -82.0)] {
            assert!(land(lon, lat), "no land at {lon},{lat}");
        }
        for (lon, lat) in [(-35.0, 30.0), (-150.0, 0.0), (80.0, -30.0), (-20.0, -30.0)] {
            assert!(!land(lon, lat), "land in the sea at {lon},{lat}");
        }
    }
}
