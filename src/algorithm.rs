//! VideoHash 3 combines a wavelet hash of a JPEG contact sheet with the
//! dominant colors of an 8 × 8 grid on the horizontal strip of all frames.
//! Input is the chronological sequence of 144 × 144 JPEGs at 1 fps.

use crate::{pixels::rgb_lanczos, Rgb};
use libjpeg_turbo_rs::{
    compress, decompress_to, DecodeLimits, Decoder, PixelFormat, ScalingFactor, Subsampling,
};
use perceptual_whash as whash;

const SIDE: usize = 144;
const WIDTH: usize = 1024;
const TILE_HEIGHT: usize = SIDE / 8;

pub fn hash(frames: &[Rgb<'_>]) -> Vec<String> {
    if frames.is_empty() {
        return Vec::new();
    }
    let mut sheet = Collage::new(frames.len());
    for (i, frame) in frames.iter().enumerate() {
        sheet.paste(i, frame);
    }
    sheet.finish(color_bits(frames))
}

fn jpeg_decoder(data: &[u8]) -> Result<Decoder<'_>, &'static str> {
    let limits = DecodeLimits {
        max_width: SIDE,
        max_height: SIDE,
        max_pixels: (SIDE * SIDE) as u64,
        ..DecodeLimits::default()
    };
    let decoder = Decoder::new_with_limits(data, limits).map_err(|_| "invalid JPEG frame")?;
    let header = decoder.header();
    if header.width() != SIDE
        || header.height() != SIDE
        || header.precision != 8
        || !matches!(header.components.len(), 1 | 3)
        || header.is_lossless
    {
        return Err("expected a 144 x 144 8-bit DCT JPEG");
    }
    Ok(decoder
        .with_output_format(PixelFormat::Rgb)
        .with_stop_on_warning(true))
}

pub fn hash_jpeg(frames: &[&[u8]]) -> Result<Vec<String>, &'static str> {
    let mut sheet = Collage::new(frames.len());
    let scale = sheet.draft_scale();
    let width = frames.len() * SIDE / 8;
    let mut tile = Vec::with_capacity(width * TILE_HEIGHT * 3);
    let mut mask = 0;
    // Keep just one of the eight color columns in memory. When a boundary
    // bisects a frame, reuse its decoded pixels at the next column's start.
    let mut overlap = None;
    for col in 0..8 {
        let left = col * width;
        let right = left + width;
        let start = left.div_ceil(SIDE);
        let mut pixels = Vec::new();
        pixels.extend(overlap.take());
        for (offset, data) in frames[start..right.div_ceil(SIDE)].iter().enumerate() {
            let decoder = jpeg_decoder(data)?;
            let full = decoder.decode_image().map_err(|_| "invalid JPEG frame")?;
            let draft;
            let thumb = if let Some(factor) = scale {
                draft = decoder
                    .with_scale(factor)
                    .decode_image()
                    .map_err(|_| "invalid JPEG thumbnail")?;
                &draft
            } else {
                &full
            };
            sheet.paste(
                start + offset,
                &Rgb {
                    width: thumb.width,
                    height: thumb.height,
                    pixels: &thumb.data,
                },
            );
            pixels.push(full.data);
        }
        let column: Vec<_> = pixels
            .iter()
            .map(|data| Rgb {
                width: SIDE,
                height: SIDE,
                pixels: data,
            })
            .collect();
        mask |= color_column(&column, col, left % SIDE, width, &mut tile);
        if !right.is_multiple_of(SIDE) {
            overlap = pixels.pop();
        }
    }
    Ok(sheet.finish(mask))
}

struct Collage {
    cols: usize,
    spacing: usize,
    height: usize,
    side: usize,
    canvas: Vec<u8>,
}

impl Collage {
    fn new(count: usize) -> Self {
        let cols = (count as f64).sqrt().round() as usize;
        let rows = count.div_ceil(cols);
        // Keep MakeCollage's operation order. For example, with 27 rows and
        // columns the unrounded height is just above 1024, so ceil adds a row.
        let scale = WIDTH as f64 / (cols * SIDE) as f64;
        let scaled_side = scale * SIDE as f64;
        let spacing = scaled_side.ceil() as usize;
        let height = (scaled_side * rows as f64).ceil() as usize;
        // Pillow's thumbnail never enlarges a small frame. Short clips thus
        // retain black gaps between frames, even when the last row is full.
        let side = SIDE.min(spacing);
        Self {
            cols,
            spacing,
            height,
            side,
            canvas: vec![0; WIDTH * height * 3],
        }
    }

    // Image.thumbnail uses reducing_gap=2.0 and JpegImageFile.draft
    // selects the largest supported reduction that preserves that margin.
    fn draft_scale(&self) -> Option<ScalingFactor> {
        [8, 4, 2]
            .into_iter()
            .find(|&d| d * 2 * self.side <= SIDE)
            .map(|d| ScalingFactor::try_new(1, d as u32).expect("supported JPEG reduction"))
    }

    fn paste(&mut self, i: usize, frame: &Rgb<'_>) {
        let x = i % self.cols * self.spacing;
        let y = i / self.cols * self.spacing;
        if x >= WIDTH || y >= self.height {
            return;
        }
        let side = self.side;
        let thumbnail;
        let data = if side == SIDE {
            frame.pixels
        } else {
            thumbnail = rgb_lanczos(frame, side, side);
            &thumbnail
        };
        let len = 3 * side.min(WIDTH - x);
        for row in 0..side.min(self.height - y) {
            let dst = 3 * ((y + row) * WIDTH + x);
            let src = 3 * row * side;
            self.canvas[dst..dst + len].copy_from_slice(&data[src..src + len]);
        }
    }

    fn finish(self, colors: u64) -> Vec<String> {
        wavelet(self.canvas, self.height)
            .map(|bits| vec![format!("{:016x}", bits ^ colors)])
            .unwrap_or_default()
    }
}

fn wavelet(canvas: Vec<u8>, height: usize) -> Option<u64> {
    // MakeCollage saves the sheet using Pillow's default quality and 4:2:0
    // subsampling. ImageHash reads the decoded RGB, including JPEG rounding.
    let encoded = compress(
        &canvas,
        WIDTH,
        height,
        PixelFormat::Rgb,
        75,
        Subsampling::S420,
    )
    .ok()?;
    drop(canvas);
    let pixels = decompress_to(&encoded, PixelFormat::Rgb).ok()?.data;
    let image = Rgb {
        width: WIDTH,
        height,
        pixels: &pixels,
    };
    // With two frames the sheet is 1024 × 2048, taller than a still thumbnail.
    let hashes = whash::hash_collage(&image).ok()?;
    u64::from_str_radix(hashes.first()?, 16).ok()
}

fn color_bits(frames: &[Rgb<'_>]) -> u64 {
    // Only materialize one tile at a time. A tile can span frame boundaries.
    let width = frames.len() * SIDE / 8;
    let mut tile = Vec::with_capacity(width * TILE_HEIGHT * 3);
    let mut mask = 0;
    for col in 0..8 {
        mask |= color_column(frames, col, col * width, width, &mut tile);
    }
    mask
}

fn color_column(
    frames: &[Rgb<'_>],
    col: usize,
    left: usize,
    width: usize,
    tile: &mut Vec<u8>,
) -> u64 {
    let mut mask = 0;
    for row in 0..8 {
        let top = row * TILE_HEIGHT;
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
            pixels: tile,
        };
        let reduced = rgb_lanczos(&image, 16, 16);
        // Each pair of tile rows is compared to red, green, blue or gray.
        mask |= u64::from(matches_color(&reduced, row / 2)) << (63 - (row * 8 + col));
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
    // With PYTHONHASHSEED=0, CPython 3.12 visits green before gray,
    // then blue and red. max() keeps the first maximum in that order.
    // The RGB fallback requires a lead of more than 10% of 256.
    if counts[3] > counts[1] && counts[3] >= counts[0].max(counts[2]) {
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

#[test]
fn matches_videohash_3_after_jpeg_round_trip() {
    // VideoHash 3.0.1 and Pillow 13.0.0. Seven blue JPEGs with decoded
    // RGB (0, 0, 254) leave black gaps in a three-column contact sheet.
    let blue = [0, 0, 254].repeat(SIDE * SIDE);
    let frame = Rgb {
        width: SIDE,
        height: SIDE,
        pixels: &blue,
    };
    assert_eq!(hash(&[frame; 7]), ["f6f6f6f67f3fc000"]);

    // Four runs of red, green, blue and gray, already JPEG-decoded.
    // At 121 frames the collage also downsizes each thumbnail.
    let solids = [[224, 13, 32], [34, 215, 12], [57, 22, 212], [82, 82, 82]]
        .map(|color| color.repeat(SIDE * SIDE));
    let frames: Vec<_> = (0..121)
        .map(|i| Rgb {
            width: SIDE,
            height: SIDE,
            pixels: &solids[i * 4 / 121],
        })
        .collect();
    assert_eq!(hash(&frames), ["c0c3cfcffc0c0ccc"]);
}

#[test]
fn preserves_makecollage_rounding_at_twenty_seven_columns() {
    // VideoHash 3.0.1, Pillow 13.0.0, JPEG blue decoded at quality 90.
    // MakeCollage allocates 1025 rows here. A 1024-row sheet flips 34 bits.
    let blue = [0, 0, 254].repeat(SIDE * SIDE);
    let frame = Rgb {
        width: SIDE,
        height: SIDE,
        pixels: &blue,
    };
    assert_eq!(hash(&[frame; 704]), ["f0f0f0f00f0fff00"]);
}

#[cfg(test)]
fn texture(t: usize) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(SIDE * SIDE * 3);
    for y in 0..SIDE {
        for x in 0..SIDE {
            rgb.extend([
                (13 * x + 7 * y + 17 * t) as u8,
                ((5 * x) ^ (17 * y) ^ (59 * t)) as u8,
                (x * y + 19 * y + t * x) as u8,
            ]);
        }
    }
    compress(&rgb, SIDE, SIDE, PixelFormat::Rgb, 90, Subsampling::S420).unwrap()
}

#[test]
fn textured_pair_retains_the_reference_wavelet_bits() {
    // Pillow 13.0.0 wrote the reference input frames at quality 90.
    let jpegs = [texture(0), texture(1)];
    let expected = ["f0f030f8f0f0f0f0"];
    assert_eq!(
        hash_jpeg(&jpegs.each_ref().map(Vec::as_slice)).unwrap(),
        expected
    );
    let pixels = jpegs.map(|jpeg| decompress_to(&jpeg, PixelFormat::Rgb).unwrap().data);
    let frames = pixels.each_ref().map(|buf| Rgb {
        width: SIDE,
        height: SIDE,
        pixels: buf,
    });
    // VideoHash 3.0.1 using the 1024 × 2048 sheet for these two frames.
    assert_eq!(hash(&frames), expected);
}

#[test]
fn matches_pillow_draft_for_a_long_clip() {
    // 64 textured regions of 4 × 4 frames. VideoHash 3.0.1 and Pillow
    // 13.0.0 use a half-scale JPEG decode, then Lanczos from 72 to 32.
    // Resizing full RGB frames instead changes 14 of the 64 bits.
    let images: Vec<_> = (0..64).map(texture).collect();
    let frames: Vec<_> = (0..1024)
        .map(|i| images[(i / 128) * 8 + (i % 32) / 4].as_slice())
        .collect();
    assert_eq!(hash_jpeg(&frames).unwrap(), ["d988c7145119d216"]);
}

#[test]
fn jpeg_rejects_invalid_data_and_dimensions() {
    assert!(hash_jpeg(&[b"not a JPEG"]).is_err());
    let image = texture(0);
    assert!(hash_jpeg(&[&image[..image.len() / 2]]).is_err());
    for width in [SIDE - 1, SIDE + 1] {
        let data = compress(
            &vec![127; width * SIDE * 3],
            width,
            SIDE,
            PixelFormat::Rgb,
            90,
            Subsampling::S420,
        )
        .unwrap();
        assert!(hash_jpeg(&[&data]).is_err());
    }
}

#[test]
fn draft_scale_transitions() {
    for (n, d) in [(812, 1), (813, 2), (4096, 4), (16384, 8)] {
        let draft = Collage::new(n).draft_scale().unwrap_or_default();
        assert_eq!(draft.scale_dim(SIDE), SIDE / d);
    }
}

#[test]
fn color_ties_follow_imagedominantcolor_with_seed_zero() {
    for (channel, color) in [[255, 0, 0], [0, 255, 0], [0, 0, 255]]
        .into_iter()
        .enumerate()
    {
        let mut tile = color.repeat(128);
        tile.resize(256 * 3, 0);
        assert_eq!(matches_color(&tile, 3), channel != 1);
        assert_eq!(matches_color(&tile, channel), channel == 1);
    }
}
