# RAR and 7z validation

English | [日本語](README.ja.md)

## Objective and conclusion

The test investigated whether a Rust process on Ubuntu could read CBR (RAR) and CB7 (7z) archives and retrieve individual page byte sequences as required by the comic reader. The native API of libarchive 3.8.9 was evaluated in a Rust prototype independent of the existing GPUI viewer.

Arbitrary pages could be retrieved from uncompressed RAR5 image books and solid and non-solid 7z image books. RAR4 normal compression and RAR5 solid compression could also be read using official libarchive regression test fixtures.

The installed 7z 26.02 could list the compressed RAR5 archive used in this test, but extraction failed with `Unsupported Method` ([7z validation log](7z-rar.log)). In this environment, libarchive is therefore better suited to reading RAR than delegating to the external 7z command. libarchive lists support for reading RAR4, RAR5, and 7z, with limitations for RAR formats.

## Test method

- Rust 1.100.0, libarchive 3.8.9, 7z 26.02, AMD Ryzen 5 5600X.
- Used 200 synthetic PNG images (256×256, approximately 192 KiB/page) and one non-image file.
- Generated independent random images and a separate set of similar images suited to solid compression.
- Called the libarchive read API through Rust FFI. Listed the files, selected images, and sorted the test's `pN.png` filenames numerically.
- Reopened the archive each time for pages 1, 200, 2, 100, 99, and 200, reading only the requested data into memory. Checked byte-for-byte equality with the original PNG.
- Limited each page read to 64 MiB. Archive contents were never extracted to disk.
- Measured the time to list, find, and finish reading a page with `Instant`, excluding comparison with the original data. No page cache was used.

## Results

| Format | Numeric ordering of 200 image pages | Random page jumps and byte equality | Compressed data |
| --- | --- | --- | --- |
| RAR5 / CBR (uncompressed) | Pass | Pass | Synthetic PNGs |
| 7z / CB7 (LZMA2, solid) | Pass | Pass | 1 block |
| 7z / CB7 (LZMA2, non-solid) | Pass | Pass | 201 blocks |
| RAR4 (normal compression) | Not applicable | Successfully extracted 3 files from official fixtures | Non-image files |
| RAR5 (solid) | Not applicable | Successfully extracted 7 files from official fixtures | Non-image files |

Requests for nonexistent pages returned errors, and the application also rejected corrupt RAR archives in which no images could be listed. libarchive sometimes returned a corrupt RAR as an empty archive, so its return value alone was insufficient to establish whether opening the book succeeded.

The 7z archives of independent images were approximately 39.4 MB whether solid or non-solid. Archives of similar images were approximately 0.60 MB with solid compression and 39.4 MB with non-solid compression, demonstrating the difference in compression behavior.

The following measurements are from one run on the similar-image set. They exclude image decoding, GPU rendering, and cold-cache measurements. This was a very small fixture and the numbers should not be interpreted as performance for actual comics.

| Format | Listing | Page 1 | Page 200 | Page 99 |
| --- | ---: | ---: | ---: | ---: |
| RAR5 uncompressed | 3.0 ms | 0.3 ms | 2.5 ms | 1.1 ms |
| 7z solid | 0.4 ms | 0.5 ms | 4.4 ms | 4.6 ms |
| 7z non-solid | 0.2 ms | 0.2 ms | 0.2 ms | 0.2 ms |

Solid compression shares a compression dictionary across multiple files, so retrieving an individual file may require processing earlier data. Timing in this test varied by read position. The read order depends on the internal archive order, and the numerically ordered page 200 of a comic need not be at the end of the compressed stream.

The peak RSS of the full test process was about 10 MiB. Measurements used a 4 MiB compression dictionary and small pages. They do not establish memory requirements for archives with larger dictionaries.

See the [Independent-image log](result.log) and [Similar-image log](correlated.log) for details.

## Recommendations for the production implementation

- Add a RAR and 7z archive reading adapter to the existing `Book` input sources.
- Manage display order independently of archive entry identifiers and physical order. Reuse the existing natural ordering comparator.
- Have a dedicated background worker for each book own the libarchive handle. To avoid decompressing the same data repeatedly, prefetching should account for the required page processing order and physical order.
- Backward navigation or distant jumps in a solid archive may require rereading from the beginning. Combine the page cache with request cancellation.
- Adopt a safe Rust binding or create a small RAII wrapper. The FFI in this test was for validation only. Non-UTF-8 filenames, duplicate entries, native library distribution, and error classification belong in the production implementation.

Multipart archives, encryption, newer RAR5 compression methods, partial recovery from corrupt data, random jumps in actual solid CBR archives, and memory usage and responsiveness for actual multi-GB books have not been validated. Collect real-world samples and test them early.

## Reproduction

Run from the repository root. Requires Python 3, Rust, 7z, and the libarchive runtime library. The prototype linked directly to the installed Ubuntu `libarchive.so.13`. A portable production implementation should use the development package or appropriate build configuration.

```bash
workdir=$(mktemp -d)
src=poc/gpui-reader/validation/archives
python3 "$src/make_fixture.py" "$workdir/fixture"
python3 "$src/make_fixture.py" "$workdir/correlated" --correlated
mise exec -- rustc --edition 2024 -O -l 'dylib:+verbatim=libarchive.so.13' "$src/probe.rs" -o "$workdir/probe"
# Optional: fetch official compressed RAR fixtures (requires a network connection)
python3 "$src/fetch_upstream.py" "$workdir/upstream"
/usr/bin/time -v "$workdir/probe" "$workdir/fixture" "$workdir/upstream/test_read_format_rar_compress_normal.rar" "$workdir/upstream/test_read_format_rar5_solid.rar"
/usr/bin/time -v "$workdir/probe" "$workdir/correlated"
```

Without the official fixtures, you can rerun the synthetic-image tests by passing only `"$workdir/fixture"` to `probe`.

## References

- [Official libarchive repository](https://github.com/libarchive/libarchive)
- [Official libarchive API examples](https://github.com/libarchive/libarchive/wiki/Examples)
- [RARLAB RAR5 container specification](https://www.rarlab.com/technote.htm)
- [libarchive v3.8.9 RAR4 normal compression test fixture](https://github.com/libarchive/libarchive/blob/v3.8.9/libarchive/test/test_read_format_rar_compress_normal.rar.uu)
- [libarchive v3.8.9 RAR5 solid compression test fixture](https://github.com/libarchive/libarchive/blob/v3.8.9/libarchive/test/test_read_format_rar5_solid.rar.uu)
