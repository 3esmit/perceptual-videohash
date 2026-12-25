//! VideoHash 3 combines a wavelet hash of a JPEG contact sheet with the
//! dominant colors of an 8 × 8 grid on the horizontal strip of all frames.
//! Input is the chronological sequence of decoded 144 × 144 JPEGs at 1 fps.

use crate::{pixels::rgb_lanczos, Rgb};
use jpeg_encoder::{ColorType, Encoder};
use perceptual_whash as whash;
use zune_jpeg::JpegDecoder;

const SIDE: usize = 144;
const WIDTH: usize = 1024;
const TILE_HEIGHT: usize = SIDE / 8;

pub fn hash(frames: &[Rgb<'_>]) -> Vec<String> {
    if frames.is_empty() {
        return Vec::new();
    }
    let Some(wavelet) = collage_hash(frames) else {
        return Vec::new();
    };
    vec![format!("{:016x}", wavelet ^ color_bits(frames))]
}

fn collage_hash(frames: &[Rgb<'_>]) -> Option<u64> {
    let cols = (frames.len() as f64).sqrt().round() as usize;
    let rows = frames.len().div_ceil(cols);
    let spacing = WIDTH.div_ceil(cols);
    let height = (rows * WIDTH).div_ceil(cols);
    // Pillow's thumbnail never enlarges a small frame. Short clips thus
    // retain black gaps between frames, even when the last row is full.
    let side = SIDE.min(spacing);
    let mut canvas = vec![0; WIDTH * height * 3];
    for (i, frame) in frames.iter().enumerate() {
        let x = i % cols * spacing;
        let y = i / cols * spacing;
        if x >= WIDTH || y >= height {
            continue;
        }
        let thumbnail;
        let data = if side == SIDE {
            frame.pixels
        } else {
            thumbnail = rgb_lanczos(frame, side, side);
            &thumbnail
        };
        let len = 3 * side.min(WIDTH - x);
        for row in 0..side.min(height - y) {
            let dst = 3 * ((y + row) * WIDTH + x);
            let src = 3 * row * side;
            canvas[dst..dst + len].copy_from_slice(&data[src..src + len]);
        }
    }
    // MakeCollage saves a default-quality JPEG before ImageHash opens it.
    prepare_ycbcr(&mut canvas, height);
    let mut encoded = Vec::new();
    Encoder::new(&mut encoded, 75)
        .encode(&canvas, WIDTH as u16, height as u16, ColorType::Ycbcr)
        .ok()?;
    drop(canvas);
    let pixels = JpegDecoder::new(encoded.as_slice()).decode().ok()?;
    let image = Rgb {
        width: WIDTH,
        height,
        pixels: &pixels,
    };
    // With two frames the sheet is 1024 × 2048, taller than a still thumbnail.
    let hashes = whash::hash_collage(&image).ok()?;
    u64::from_str_radix(hashes.first()?, 16).ok()
}

// jpeg-encoder 0.6 decimates chroma. Supply the 2 × 2 averages used by
// Pillow's JPEG codec, including its alternating bias at half steps.
fn prepare_ycbcr(canvas: &mut [u8], height: usize) {
    for p in canvas.chunks_exact_mut(3) {
        let (r, g, b) = (i32::from(p[0]), i32::from(p[1]), i32::from(p[2]));
        p[0] = ((19595 * r + 38470 * g + 7471 * b + 32768) >> 16) as u8;
        p[1] = (128 + ((-11059 * r - 21709 * g + 32768 * b + 32767) >> 16)) as u8;
        p[2] = (128 + ((32768 * r - 27439 * g - 5329 * b + 32767) >> 16)) as u8;
    }
    for y in (0..height).step_by(2) {
        let next = (y + 1).min(height - 1);
        for x in (0..WIDTH).step_by(2) {
            let bias = 1 + (x / 2 % 2) as u16;
            for c in [1, 2] {
                let i = (y * WIDTH + x) * 3 + c;
                let j = (next * WIDTH + x) * 3 + c;
                let sum = [i, i + 3, j, j + 3]
                    .map(|k| u16::from(canvas[k]))
                    .iter()
                    .sum::<u16>();
                let value = ((sum + bias) / 4) as u8;
                for k in [i, i + 3, j, j + 3] {
                    canvas[k] = value;
                }
            }
        }
    }
}

fn color_bits(frames: &[Rgb<'_>]) -> u64 {
    // Only materialize one tile at a time. A tile can span frame boundaries.
    let width = frames.len() * SIDE / 8;
    let mut tile = Vec::with_capacity(width * TILE_HEIGHT * 3);
    let mut mask = 0;
    for index in 0..64 {
        let top = index / 8 * TILE_HEIGHT;
        let left = index % 8 * width;
        tile.clear();
        for y in top..top + TILE_HEIGHT {
            let mut x = left;
            while x < left + width {
                let offset = x % SIDE;
                let count = (SIDE - offset).min(left + width - x);
                let start = (y * SIDE + offset) * 3;
                tile.extend_from_slice(&frames[x / SIDE].pixels[start..start + count * 3]);
                x += count;
            }
        }
        let image = Rgb {
            width,
            height: TILE_HEIGHT,
            pixels: &tile,
        };
        let reduced = rgb_lanczos(&image, 16, 16);
        // Each pair of tile rows is compared to red, green, blue or gray.
        mask = (mask << 1) | u64::from(matches_color(&reduced, index / 16));
    }
    mask
}

fn matches_color(rgb: &[u8], target: usize) -> bool {
    let mut counts = [0usize; 4];
    for p in rgb.chunks_exact(3) {
        let channel = if p[0] > p[1] && p[0] > p[2] {
            0
        } else if p[1] > p[0] && p[1] > p[2] {
            1
        } else if p[2] > p[0] && p[2] > p[1] {
            2
        } else {
            3
        };
        counts[channel] += 1;
    }
    // Python set iteration makes exact gray/color ties ambiguous. Give
    // gray a stable priority. RGB requires a lead of more than 10% of 256.
    if counts[..3].iter().all(|&v| v <= counts[3]) {
        return target == 3;
    }
    target < 3 && (0..3).all(|c| c == target || counts[target] > counts[c] + 25)
}

#[test]
fn matches_videohash_3_for_four_color_sequence() {
    let solids = [[224, 12, 32], [34, 216, 12], [56, 22, 212], [82, 82, 82]]
        .map(|color| color.repeat(SIDE * SIDE));
    let frames: Vec<_> = (0..64)
        .map(|i| Rgb {
            width: SIDE,
            height: SIDE,
            pixels: &solids[i / 16],
        })
        .collect();
    assert_eq!(hash(&frames), ["c0c0cfcf0c0cfcfc"]);
}
