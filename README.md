# videohash

Version 0.1.0

VideoHash 3 in Rust using a wavelet hash and dominant colors from sampled video frames.

| API | Reference | Median time saved | Speedup range | Rust faster | Exact matches |
| --- | --- | ---: | ---: | ---: | ---: |
| `hash` | VideoHash 3.0.1 | **91.32%** | 5.47×–20.49× | 5/5 | 5/5 |
| `hash_jpeg` | VideoHash 3.0.1 | **78.78%** | 2.22×–4.83× | 3/3 | 3/3 |

The reference uses intermediate files. Rust receives RGB frames or JPEG buffers.

Each case counts equally in the median. [See per-input timings and resource use](#performance).

## Usage

Add the library to a Rust project with Cargo.

```sh
cargo add --git https://github.com/3esmit/rust-videohash.git --branch main videohash
```

```rust
use videohash::Rgb;

let rgb = vec![127; 144 * 144 * 3];
let image = Rgb { width: 144, height: 144, pixels: &rgb };
let signature = videohash::hash(&[image, image], &[]).unwrap();
```

Pass 1 to 16,384 frames in display order at one frame per second. For `hash`, decode each 144×144 JPEG into packed row-major RGB8, using 62,208 bytes per frame. Pass `&[]` for `thumbnails`.

When the original JPEG files are available, pass their bytes directly to `hash_jpeg`. Each frame must be a 144×144, 8-bit grayscale or three-component DCT JPEG. Invalid input returns an error.

```rust,no_run
let jpeg = std::fs::read("frame.jpg").unwrap();
let signature = videohash::hash_jpeg(&[&jpeg]).unwrap();
```

Starting at 813 frames, Pillow 13 can decode the JPEG at half, quarter or eighth resolution for the contact sheet. `hash_jpeg` uses the same scaling before Lanczos resizing and keeps the full-resolution colors for the strip. The decoded RGB passed to `hash` cannot recover this operation. Long clips can therefore produce different hashes across these two entry points. The JPEG path retains at most one of the eight strip columns of decoded frames at a time.

The `Vec<String>` normally contains a single 16-digit hexadecimal hash for the entire clip. Compare the 64 decoded bits by Hamming distance. A failed contact sheet conversion yields an empty vector.

The algorithm combines the wavelet hash of a JPEG contact sheet with the dominant colors of an 8×8 grid over a horizontal strip of all frames. The sheet uses Pillow's default JPEG quality of 75 and 4:2:0 chroma subsampling. The pure Rust `libjpeg-turbo-rs` codec encodes and decodes it in memory. JPEG rounding affects the wavelet bits, especially on sheets with large black margins.

For dominant-color ties, this implementation follows imagedominantcolor 1.0.1 on CPython 3.12 with `PYTHONHASHSEED=0`. Green takes priority over gray, which precedes blue and red. Other Python seeds can select a different winner.

## Release builds

The [release workflow](.github/workflows/release.yml) builds and tests this package with Rust 1.90.0 on Linux and macOS (x86-64 and ARM64) and Windows (x86-64 MSVC). Pull requests and manual runs produce one archive per target in GitHub Actions.

Every target uses the same generated `Cargo.lock` for a given run. Each archive contains the source tree and lockfile in `source/`, the library and its Rust dependencies in `lib/`, and the compiler details in `rustc.txt`. Prebuilt `.rlib` files require the matching target and Rust toolchain. To rebuild from source, run `cargo build --release --locked --all-features` in `source/`.

Pushing a new tag matching the package version (for example, `v1.2.3` for version `1.2.3`) creates a draft GitHub release with all five archives and `SHA256SUMS` after all builds pass. Review the draft before publishing.

## Performance

Times are medians per call. Time saved is the difference between the reference and Rust times divided by the reference time. Speedup is the reference time divided by the Rust time. Values above 1× favor Rust.

Sizes list frame count, width and height. VideoHash reads JPEGs and creates intermediate files. Rust accepts decoded RGB or compressed frames. The 1,024-frame cases share 64 JPEG buffers, each used 16 times.

### `hash` vs. VideoHash 3.0.1

| Input | Time vs. reference | Speedup | Rust (µs) | Reference (µs) |
| --- | ---: | ---: | ---: | ---: |
| 2×144×144 pattern | **81.73% less** | 5.47× | 46,655.416 | 255,337.13 |
| 7×144×144 colors | **91.02% less** | 11.14× | 30,557.458 | 340,404.574 |
| 16×144×144 pattern | **95.12% less** | 20.49× | 21,601.514 | 442,644.36 |
| 31×144×144 noise | **91.32% less** | 11.52× | 54,097.254 | 623,051.329 |
| 64×144×144 pattern | **94.46% less** | 18.05× | 79,215.204 | 1,429,478.19 |

### `hash_jpeg` vs. VideoHash 3.0.1

| Input | Time vs. reference | Speedup | Rust (µs) | Reference (µs) |
| --- | ---: | ---: | ---: | ---: |
| 1024×144×144 colors 4:4:4 | **79.31% less** | 4.83× | 1,114,461.338 | 5,385,990.074 |
| 1024×144×144 noise 4:2:2 | **54.89% less** | 2.22× | 2,082,021.415 | 4,615,650.141 |
| 1024×144×144 pattern 4:2:0 | **78.78% less** | 4.71× | 1,366,837.727 | 6,439,796.831 |

<details>
<summary>hash — latency, throughput, CPU, memory, allocations and I/O</summary>

Each row uses 51 warm Rust calls and 21 reference calls. CPU is mean process time per call. Peak RSS includes the input, libraries and runtime. PSS counts a proportional share of resident pages. VM includes virtual reservations.

| Input | Rust p95 µs | Ref p95 µs | Rust calls/s |
| --- | ---: | ---: | ---: |
| 2×144×144 pattern | 96,937 | 346,587 | 21.43 |
| 7×144×144 colors | 41,702 | 543,800 | 32.73 |
| 16×144×144 pattern | 32,860 | 499,685 | 46.29 |
| 31×144×144 noise | 66,615 | 1,028,428 | 18.49 |
| 64×144×144 pattern | 120,675 | 2,234,124 | 12.62 |

| Input | CPU µs | Ref CPU µs | Peak RSS MiB | Ref RSS MiB | End PSS MiB | Peak VM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2×144×144 pattern | 48,871 | 268,751 | 20.03 | 80.10 | 19.31 | 24.52 |
| 7×144×144 colors | 37,596 | 374,424 | 18.85 | 77.08 | 18.14 | 23.29 |
| 16×144×144 pattern | 25,728 | 449,493 | 19.30 | 76.70 | 18.59 | 23.77 |
| 31×144×144 noise | 33,543 | 785,583 | 20.20 | 76.79 | 19.49 | 24.77 |
| 64×144×144 pattern | 80,585 | 1,563,676 | 19.57 | 76.75 | 18.86 | 24.74 |

Each heap column is in bytes. The allocation counts separate new allocations and reallocations. Growth sums requests plus positive resize increments. Output is live heap held by the returned value.

| Input | Input B | First peak | Warm peak | Alloc / realloc | Growth | Output |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2×144×144 pattern | 124,416 | 15,800,182 | 15,779,670 | 1263 / 1 | 31,794,373 | 40 |
| 7×144×144 colors | 435,456 | 12,628,342 | 12,605,878 | 234 / 0 | 19,626,449 | 40 |
| 16×144×144 pattern | 995,328 | 12,763,757 | 12,737,765 | 234 / 0 | 19,767,084 | 40 |
| 31×144×144 noise | 1,928,448 | 12,993,643 | 12,961,771 | 234 / 0 | 20,005,670 | 40 |
| 64×144×144 pattern | 3,981,312 | 13,057,645 | 13,038,469 | 18410 / 192 | 29,768,204 | 40 |

The first call includes lazy initialization. The last two columns count minor page faults and involuntary context switches across the CPU batch. The rate uses the supplied input bytes.

| Input | First µs | MiB/s | User µs | System µs | CPU use | Batch calls | Faults | Switches |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2×144×144 pattern | 57,348 | 2.54 | 48,871 | 0 | 100.00% | 7 | 0 | 2 |
| 7×144×144 colors | 18,618 | 13.59 | 37,536 | 60.43 | 100.00% | 7 | 0 | 1 |
| 16×144×144 pattern | 23,208 | 43.94 | 25,701 | 27.57 | 100.00% | 7 | 0 | 1 |
| 31×144×144 noise | 41,148 | 34.00 | 33,543 | 0 | 99.99% | 7 | 0 | 1 |
| 64×144×144 pattern | 127,878 | 47.93 | 80,585 | 0 | 99.97% | 7 | 0 | 2 |

Initial RSS includes the input. Private memory and the mapped stack are end-of-batch values. Retained bytes count live heap after dropping the first result, including any lazy tables.

| Input | Initial RSS MiB | End RSS MiB | Private MiB | Mapped stack KiB | Retained B |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2×144×144 pattern | 1.98 | 20.03 | 19.25 | 132 | 20,512 |
| 7×144×144 colors | 2.28 | 18.85 | 18.07 | 132 | 22,464 |
| 16×144×144 pattern | 2.75 | 19.30 | 18.52 | 132 | 25,992 |
| 31×144×144 noise | 3.64 | 20.20 | 19.42 | 132 | 31,872 |
| 64×144×144 pattern | 5.66 | 19.57 | 18.79 | 132 | 19,176 |

Disk traffic, block I/O operations and scheduling counters below cover the full CPU batch. Swap is measured at the end.

| Input | Read B | Write B | Blocks in / out | Major faults | Voluntary switches | Swap KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2×144×144 pattern | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 7×144×144 colors | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 16×144×144 pattern | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 31×144×144 noise | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 64×144×144 pattern | 0 | 0 | 0 / 0 | 0 | 0 | 0 |

</details>

<details>
<summary>hash_jpeg — latency, throughput, CPU, memory, allocations and I/O</summary>

Each row uses 21 warm Rust calls and 21 reference calls. CPU is mean process time per call. Peak RSS includes the input, libraries and runtime. PSS counts a proportional share of resident pages. VM includes virtual reservations.

| Input | Rust p95 µs | Ref p95 µs | Rust calls/s |
| --- | ---: | ---: | ---: |
| 1024×144×144 colors 4:4:4 | 1,278,369 | 7,756,797 | 0.897 |
| 1024×144×144 noise 4:2:2 | 3,163,622 | 6,514,135 | 0.480 |
| 1024×144×144 pattern 4:2:0 | 1,833,905 | 8,045,712 | 0.732 |

| Input | CPU µs | Ref CPU µs | Peak RSS MiB | Ref RSS MiB | End PSS MiB | Peak VM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1024×144×144 colors 4:4:4 | 1,067,188 | 5,618,799 | 16.85 | 193.35 | 16.11 | 21.37 |
| 1024×144×144 noise 4:2:2 | 1,891,163 | 5,181,363 | 18.66 | 194.04 | 17.95 | 23.59 |
| 1024×144×144 pattern 4:2:0 | 1,195,970 | 6,346,894 | 18.34 | 192.45 | 17.63 | 23.81 |

Each heap column is in bytes. The allocation counts separate new allocations and reallocations. Growth sums requests plus positive resize increments. Output is live heap held by the returned value.

| Input | Input B | First peak | Warm peak | Alloc / realloc | Growth | Output |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1024×144×144 colors 4:4:4 | 76,571 | 13,618,690 | 13,596,802 | 27066 / 104 | 239,984,649 | 40 |
| 1024×144×144 noise 4:2:2 | 1,620,921 | 13,805,628 | 13,783,740 | 31162 / 104 | 224,541,251 | 40 |
| 1024×144×144 pattern 4:2:0 | 1,052,345 | 14,050,534 | 14,028,646 | 31162 / 104 | 209,155,821 | 40 |

The first call includes lazy initialization. The last two columns count minor page faults and involuntary context switches across the CPU batch. The rate uses the supplied input bytes.

| Input | First µs | MiB/s | User µs | System µs | CPU use | Batch calls | Faults | Switches |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1024×144×144 colors 4:4:4 | 1,204,520 | 0.066 | 1,066,100 | 1087.9 | 99.12% | 7 | 0 | 278 |
| 1024×144×144 noise 4:2:2 | 1,854,399 | 0.742 | 1,889,263 | 1899.7 | 99.04% | 7 | 0 | 347 |
| 1024×144×144 pattern 4:2:0 | 1,065,269 | 0.734 | 1,195,970 | 0 | 99.86% | 7 | 0 | 28 |

Initial RSS includes the input. Private memory and the mapped stack are end-of-batch values. Retained bytes count live heap after dropping the first result, including any lazy tables.

| Input | Initial RSS MiB | End RSS MiB | Private MiB | Mapped stack KiB | Retained B |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1024×144×144 colors 4:4:4 | 2.00 | 16.85 | 16.05 | 132 | 21,888 |
| 1024×144×144 noise 4:2:2 | 3.41 | 18.66 | 17.88 | 132 | 21,888 |
| 1024×144×144 pattern 4:2:0 | 2.87 | 18.34 | 17.56 | 132 | 21,888 |

Disk traffic, block I/O operations and scheduling counters below cover the full CPU batch. Swap is measured at the end.

| Input | Read B | Write B | Blocks in / out | Major faults | Voluntary switches | Swap KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1024×144×144 colors 4:4:4 | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 1024×144×144 noise 4:2:2 | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 1024×144×144 pattern 4:2:0 | 0 | 0 | 0 / 0 | 0 | 0 | 0 |

</details>

<details>
<summary>Measurement method</summary>

Tests used Rust 1.90.0 in release mode on Linux x86-64 with an Intel Xeon Platinum 8370C. Each process used one logical CPU. Different inputs could run concurrently.

The Rust timer covers the public call on in-memory input after five warm-ups. It excludes startup, input loading, result checks and destruction. The CPU batch includes result destruction. Calls/s is the reciprocal of the median. The p95 column uses nearest rank.

A separate Rust executable measures live heap bytes above the pre-call baseline. Input, stack space and allocator overhead are excluded. All 11 warm allocation checks agreed. Exact agreement applies to the inputs and reference profiles shown.

</details>

## Implementation notes

Rust builds each color tile in a reusable buffer, avoiding the full horizontal strip and temporary PNG files. When a tile column ends partway through a frame, the JPEG path reuses the decoded pixels for the next column.

### Lossless index storage

An index can store each 16-digit hexadecimal value as 8 bytes, halving the payload. Keep the original byte order and restore leading zeros when formatting the string.

## Development

Run `cargo test --all-features` with Rust 1.90 or later.

## References

- <https://github.com/akamhy/videohash>
- <https://crates.io/crates/libjpeg-turbo-rs>
- <https://github.com/JohannesBuchner/imagehash>
- <https://github.com/python-pillow/Pillow/blob/13.0.0/src/libImaging/Resample.c>

## Origin and license

This Rust implementation is licensed under [AGPL-3.0-or-later](https://github.com/3esmit/rust-videohash/blob/main/LICENSE).
