#![doc = include_str!("../README.md")]
//! VideoHash 3 fingerprints for JPEG or decoded RGB video frames.
#![forbid(unsafe_code)]

use perceptual_core::pixels;
pub use perceptual_core::Rgb;

mod algorithm;

/// Hash one decoded 144 × 144 RGB8 JPEG per second in chronological order.
/// Pass an empty `thumbnails` slice. Returns a single hexadecimal fingerprint,
/// or an empty vector if the JPEG collage could not be processed.
///
/// Supply 1 to 16,384 frames. Invalid frame data or thumbnails return an error.
pub fn hash(frames: &[Rgb<'_>], thumbnails: &[u8]) -> Result<Vec<String>, &'static str> {
    validate_count(frames.len())?;
    if !thumbnails.is_empty() {
        return Err("invalid keyframe thumbnails");
    }
    for frame in frames {
        if frame.width != 144
            || frame.height != 144
            || frame.pixels.len() != frame.width * frame.height * 3
        {
            return Err("invalid video frame");
        }
    }
    Ok(algorithm::hash(frames))
}

/// Hash 1 to 16,384 original 144 × 144 JPEGs in chronological order at 1 fps.
///
/// For long clips, Pillow decodes a lower-resolution image directly from each
/// JPEG for the collage. The dominant color strip still uses full-resolution
/// pixels. Prefer this entry point when the compressed frames are available.
///
/// Invalid frames return an error. A failed contact sheet conversion yields
/// an empty vector, as for [`hash`].
pub fn hash_jpeg(frames: &[&[u8]]) -> Result<Vec<String>, &'static str> {
    validate_count(frames.len())?;
    algorithm::hash_jpeg(frames)
}

fn validate_count(n: usize) -> Result<(), &'static str> {
    match n {
        0 => Err("expected at least one video frame"),
        1..=16384 => Ok(()),
        _ => Err("too many video frames"),
    }
}

#[test]
fn rejects_empty_and_malformed_frames() {
    assert!(hash_jpeg(&[]).is_err());
    assert!(hash_jpeg(&vec![&[] as &[u8]; 16385]).is_err());
    assert_eq!(hash(&[], &[]), Err("expected at least one video frame"));
    let bad = Rgb {
        width: usize::MAX,
        height: 144,
        pixels: &[],
    };
    assert_eq!(hash(&[bad], &[]), Err("invalid video frame"));
}

#[test]
fn two_frames_can_form_a_tall_contact_sheet() {
    let frame = Rgb {
        width: 144,
        height: 144,
        pixels: &[0; 144 * 144 * 3],
    };
    // Black produces no wavelet bits and sets only the two gray tile rows.
    assert_eq!(hash(&[frame, frame], &[]).unwrap(), ["000000000000ffff"]);
}
