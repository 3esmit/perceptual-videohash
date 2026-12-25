# perceptual-videohash

VideoHash 3 in Rust using a wavelet hash and dominant colors from sampled video frames.

## Usage

Add the library to a Rust project with Cargo.

```sh
cargo add --git https://github.com/3esmit/perceptual-videohash.git perceptual-videohash
```

```rust
use perceptual_videohash::Rgb;

let rgb = vec![127; 144 * 144 * 3];
let image = Rgb { width: 144, height: 144, pixels: &rgb };
let signature = perceptual_videohash::hash(&[image, image], &[]).unwrap();
```

Pass 1 to 16,384 frames in display order at one frame per second. Decode each 144×144 JPEG into packed row-major RGB8, using 62,208 bytes per frame. Pass `&[]` for `thumbnails`.

The `Vec<String>` normally contains a single 16-digit hexadecimal hash for the entire clip. Compare the 64 decoded bits by Hamming distance. A failed contact sheet conversion yields an empty vector.

The algorithm combines the wavelet hash of a JPEG contact sheet with the dominant colors of an 8×8 grid over a horizontal strip of all frames. Gray wins exact ties with a color.

## Development

Run `cargo test --all-features` with Rust 1.90 or later. This library can be built and used independently of PhotoPrism.

## References

- <https://github.com/akamhy/videohash>
- <https://github.com/JohannesBuchner/imagehash>
- <https://github.com/python-pillow/Pillow/blob/13.0.0/src/libImaging/Resample.c>

## Origin and license

Extracted from the Rust similarity implementation in `3esmit/photoprism` at `cf2593cf24a7f5633393ce2afda87690086749eb`. See [AGPL-3.0-or-later](LICENSE).
