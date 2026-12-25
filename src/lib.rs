#![doc = include_str!("../README.md")]
//! VideoHash 3 fingerprints for decoded video frames.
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
    if frames.is_empty() {
        return Err("expected at least one video frame");
    }
    if frames.len() > 16384 {
        return Err("too many video frames");
    }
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

#[test]
fn rejects_empty_and_malformed_frames() {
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
