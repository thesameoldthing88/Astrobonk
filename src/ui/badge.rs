//! THE BADGE: the patch on the box. Milo behind the edge of a very small world, and home a long
//! way off, outside the frame. Drawn by the same hands as every other patch in the game, it hangs
//! on the window and the task bar, and on the file itself: `assets/icon/astrobonk.ico` is this
//! picture, written down by
//!
//! ```text
//! astrobonk --dev --badge assets/icon/astrobonk.ico     (and a .png beside it, to look at)
//! ```
//!
//! and put into the Windows program by `build.rs`. Remodel his helmet and run it again.

use super::ink::*;
use super::patches::{hue::*, UNITS};
use super::still;
use crate::content::characters::SuitKind;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;

/// The sizes Windows asks for.
const SIZES: [usize; 7] = [16, 24, 32, 48, 64, 128, 256];

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// The badge, `px` pixels across. What nobody could see at that size is left off it: a small one
/// is a face and a ring, and the face is bigger.
pub fn draw(px: usize) -> Board {
    let fine = px >= 48;
    // drawn large and brought down, so that a line thinner than a pixel is still a line
    let mut over = 1;
    while px * over < 192 {
        over *= 2;
    }
    let mut b = Board::new(px * over, px * over, UNITS);
    let o = Vec2::ZERO;

    // the patch: ink, a rim of gold, the night
    b.fill(&disc(o, 49.0), INK);
    b.fill(&disc(o, if fine { 45.8 } else { 44.6 }), GOLD);
    if fine {
        for i in 0..72 {
            let (a, lean) = (i as f32 / 72.0 * TAU, 0.035);
            let (p, q) = (Vec2::from_angle(a) * 44.4, Vec2::from_angle(a + lean) * 40.4);
            b.fill(&fatten(&[p, q], 0.95), blend(GOLD, INK, 0.30));
            b.fill(&fatten(&[p + v(-0.5, -0.5), q + v(-0.5, -0.5)], 0.55), blend(GOLD, 0xFFFFFF, 0.45));
        }
    }
    let field = disc(o, if fine { 37.8 } else { 38.5 });
    b.fill(&disc(o, if fine { 39.8 } else { 40.5 }), INK);
    b.within(&field, |b| {
        b.fill(&field, blend(NIGHT, VIOLET, 0.28));
        b.fill(&disc(v(-20.0, -26.0), 42.0), blend(NIGHT, VIOLET, 0.55));
        if fine {
            for (x, y, r) in [(-33.0, -9.0, 1.1), (30.5, 8.0, 1.5), (34.5, -5.0, 0.9), (-31.0, 9.5, 0.8), (10.0, -34.5, 1.0)] {
                b.fill(&star(v(x, y), v(r * 1.9, r * 0.7), 4, 0.0), CREAM);
            }
        }
    });

    // where he is going, and it is a long way off
    if fine {
        let (home, r) = (v(31.0, -27.0), 12.5);
        b.fill(&disc(home, r + 2.6), INK);
        b.fill(&disc(home, r), SKY);
        b.within(&disc(home, r), |b| {
            for (x, y, w, h, t) in [(-0.45, -0.30, 0.42, 0.30, 0.5), (-0.10, 0.28, 0.24, 0.40, -0.3), (0.62, 0.08, 0.26, 0.46, 0.2), (0.25, -0.72, 0.40, 0.16, 0.1)] {
                b.at(home + v(x, y) * r, Vec2::splat(r), t, |b| b.fill(&vec![(0..32).map(|i| Vec2::from_angle(i as f32 / 32.0 * TAU) * v(w, h)).collect()], MINT));
            }
            for (x, y, w) in [(-0.30, 0.02, 0.55), (0.28, 0.58, 0.40), (0.30, -0.30, 0.34)] {
                b.fill(&fatten(&[home + v(x - w * 0.5, y) * r, home + v(x + w * 0.5, y) * r], r * 0.09), 0xFFFFFF);
            }
            // the sun is behind us, up on the left
            let shade = vec![disc(home, r * 1.5).concat(), disc(home + v(-0.30, -0.34) * r, r * 1.02).concat().into_iter().rev().collect()];
            b.fill(&shade, wash(INK, 0.42));
        });
    }

    // his head, out over the top of the ring
    let near = if fine { 104.0 } else { 74.0 };
    let k = UNITS / near;
    let up = if fine { v(-7.0, -9.0) } else { v(0.0, -4.0) };
    // (`still::helmet` photographs straight on to the pixels, whatever the board has been told)
    let mut head = Board::new(b.w, b.h, UNITS);
    still::helmet(&mut head, SuitKind::Buzz, near);
    b.paste(&head, up);
    let w = still::window(SuitKind::Buzz);
    let mid = (w.mid - Vec2::splat(0.5)) * UNITS * k + up;
    let glass = w.half * UNITS * k;
    // clean glass over the photograph's, whose edge is made of triangles
    let pane = |r: f32| -> Rings {
        vec![(0..72)
            .map(|i| Vec2::from_angle(i as f32 / 72.0 * TAU))
            .map(|d| mid + d * (d.x.abs().powf(2.7) + d.y.abs().powf(2.7)).powf(-1.0 / 2.7) * glass * r)
            .collect()]
    };
    b.fill(&pane(1.045), INK);
    b.fill(&pane(0.965), blend(INK, 0x000000, 0.45));
    b.within(&pane(0.965), |b| {
        // the ground he is looking at, back again
        b.fill(&disc(mid + v(0.0, glass.y * 2.05), glass.x * 1.45), blend(INK, VIOLET, 0.34));
        if fine {
            b.at(mid, Vec2::ONE, 0.0, |b| {
                b.fill(&fatten(&[v(glass.x * 0.42, -glass.y * 0.98), v(glass.x * 0.80, -glass.y * 0.56)], glass.y * 0.07), wash(0xFFFFFF, 0.55));
                b.fill(&disc(v(glass.x * 0.875, -glass.y * 0.36), glass.y * 0.045), wash(0xFFFFFF, 0.55));
            });
        }
    });
    // and the lamp on his head is lit
    let lamp = up + v(-20.6, -17.1) * k;
    b.fill(&disc(lamp, 6.6 * k), INK);
    b.fill(&disc(lamp, 4.6 * k), CREAM);
    b.fill(&disc(lamp + v(-0.8, -0.8) * k, 2.6 * k), 0xFFFFFF);
    let eye = v(glass.y * 0.30, glass.y * 0.52) * if fine { 1.0 } else { 1.16 };
    for s in [-1.0f32, 1.0] {
        let c = mid + v(s * glass.x * 0.34, glass.y * 0.02);
        b.fill(&oval(c, eye), blend(GOLD, 0xFFFFFF, 0.38));
        if fine {
            b.fill(&oval(c + v(eye.x * 0.26, -eye.y * 0.42), eye * v(0.30, 0.24)), 0xFFFFFF);
        }
    }

    // the world he is looking over: round, small and not at all worried
    let (deep, big) = if fine { (82.0, 57.0) } else { (78.0, 54.0) };
    let ground = disc(v(0.0, deep), big);
    let all = disc(o, if fine { 45.8 } else { 44.6 });
    b.within(&all, |b| {
        b.fill(&disc(v(0.0, deep), big + 2.8), INK);
        b.fill(&ground, STEEL_LOW);
        b.within(&ground, |b| b.fill(&disc(v(-4.0, deep + 2.5), big), STEEL));
        if fine {
            for (x, y, rx, ry) in [(-17.0, 33.5, 6.4, 2.6), (9.0, 29.6, 4.0, 1.5), (20.0, 37.0, 5.2, 2.4), (-2.0, 40.0, 3.4, 1.5)] {
                b.fill(&oval(v(x, y), v(rx, ry)), STEEL_LOW);
                b.fill(&oval(v(x + 0.5, y + 0.7), v(rx * 0.82, ry * 0.68)), blend(STEEL_LOW, INK, 0.25));
            }
        }
    });
    while over > 1 {
        b = b.halved();
        over /= 2;
    }
    b
}

fn picture(px: usize) -> Image {
    let size = Extent3d { width: px as u32, height: px as u32, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, draw(px).bytes(INK), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

fn png(px: usize) -> Option<Vec<u8>> {
    let mut out = std::io::Cursor::new(Vec::new());
    let kind = bevy::image::ImageFormat::Png.as_image_crate_format()?;
    picture(px).try_into_dynamic().ok()?.write_to(&mut out, kind).ok()?;
    Some(out.into_inner())
}

/// One picture the way Windows has kept them since before there were PNGs: a bitmap from the
/// bottom up, twice as tall as it is, the second half a mask nobody has looked at for years.
fn dib(px: usize) -> Vec<u8> {
    let rgba = draw(px).bytes(INK);
    let mut out = Vec::new();
    for n in [40u32, px as u32, 2 * px as u32] {
        out.extend(n.to_le_bytes());
    }
    out.extend([1, 0, 32, 0]);
    out.extend([0u8; 24]);
    for row in rgba.chunks_exact(px * 4).rev() {
        for p in row.chunks_exact(4) {
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    out.extend(vec![0u8; px.div_ceil(32) * 4 * px]);
    out
}

/// All of them in one file.
fn ico() -> Option<Vec<u8>> {
    let art: Vec<Vec<u8>> = SIZES.iter().map(|px| if *px > 64 { png(*px) } else { Some(dib(*px)) }).collect::<Option<_>>()?;
    let mut out = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
    let mut at = 6 + 16 * SIZES.len();
    for (px, a) in SIZES.iter().zip(&art) {
        // (256 does not fit in a byte; nought means it)
        out.extend([*px as u8, *px as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((a.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += a.len();
    }
    out.extend(art.concat());
    Some(out)
}

/// `--dev --badge FILE.ico`: write it down.
pub fn write(path: &str) -> Result<(), String> {
    let bytes = ico().ok_or("the picture could not be packed")?;
    if let Some(dir) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, &bytes).map_err(|e| format!("{path}: {e}"))?;
    let to = format!("{}.png", path.trim_end_matches(".ico"));
    std::fs::write(&to, png(256).ok_or("no png")?).map_err(|e| format!("{to}: {e}"))?;
    println!("BADGE {path}: {} bytes, {} sizes", bytes.len(), SIZES.len());
    Ok(())
}
