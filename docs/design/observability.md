# Logs and metrics

English | [日本語](observability.ja.md)

This document records the diagnostics design and the instrumentation that preceded it. Panelope is a local desktop comic reader. Diagnostics should help users report failures and developers investigate opening books, turning pages, and memory use without collecting reading history.

## Before the diagnostics module

Panelope previously had performance instrumentation. The root package wrote diagnostics to standard error with `eprintln!`. Setting `PANELOPE_TRACE=1` before launch enabled detailed events. The previous implementation checked for the presence of the variable, so even `PANELOPE_TRACE=0` enabled tracing.

| Area | Current evidence | Limitation |
| --- | --- | --- |
| Opening books | Open failures in [main.rs](../../src/main.rs) | No duration or correlated outcome for opening an entire book |
| Page requests | `request`, `ready`, and `frame` events with request ID, cache hit, and elapsed time in [main.rs](../../src/main.rs) | No terminal outcome for every superseded or failed request |
| Image decoding | `decode`, `decode_error`, `discard` in [main.rs](../../src/main.rs) | Successful accepted results have duration, but discarded results and failures lack equivalent timing and correlation |
| Cache | Bytes, entries, and evictions in `ready` and `decode`; cache accounting in [cache.rs](../../src/cache.rs) | Evictions reset on book change. Cache bytes account for pixel data only |
| Thumbnails | `thumb_start`, `thumb_ready`, `thumb_error`, `thumb_discard` in [thumbnails.rs](../../src/thumbnails.rs) | Errors and discards lack duration; failures lack epoch |
| Bookshelf | `tree_scan_start` and `tree_scan_done` in [bookshelf.rs](../../src/bookshelf.rs) | No timing or correlated completion for failed or obsolete scans; emits paths |
| Other failures | Settings and history I/O, file picker, image painting, texture release in [store.rs](../../src/store.rs), [ui.rs](../../src/ui.rs), [main.rs](../../src/main.rs), and [cache.rs](../../src/cache.rs) | Free-form errors, some including personal paths |
| Environment | GPU device, driver, software rendering, viewport, and external drop events | No consistent session metadata |

`ready` measures from `Reader::request_pages` until all required images are assigned to the visible frame. `frame` measures until a GPUI next-frame callback for the same request. It approximates rendering latency and does not confirm physical presentation. Neither includes book enumeration before the first page request. Decode timing begins inside the background task, so it excludes time waiting for that task to start.

The [initial release validation](../validation/initial-release/README.md) used these events to check sequential page rendering, cache limits, and memory use. Process RSS was measured separately. The [PoC verifier](../../poc/gpui-reader/verify.py) also parses text events to calculate latency.

The earlier implementation had no unified logger, explicit log format, retention policy, or metrics summary mechanism. The vendored Linux platform already uses the `log` facade. It also wrote displayed page numbers unconditionally, and some errors and trace events contained full paths. This is sufficient for controlled performance experiments, but insufficient for routine support and reproducible performance regression checks.

## Diagnostics design

### Local structured logging

Use `tracing` for application events. [diagnostics.rs](../../src/diagnostics.rs) implements an event-only subscriber with `serde_json` for filtering and JSON formatting. This uses the existing dependency set. Read diagnostic settings at startup and initialize the subscriber in `main()` before GPUI and background tasks. Reuse the existing Store settings loader. Until the subscriber is initialized, report configuration read failures to stderr using fixed error categories. Integrate WARN and ERROR dependency records from the `log` facade as fixed event categories without their raw messages. Keep translated user-facing errors in the UI.

| Level | Content |
| --- | --- |
| ERROR | Operation failed and the user cannot complete it, such as opening a book or saving settings |
| WARN | Recoverable failures, such as failed prefetching or damaged settings recovered with defaults |
| INFO | Application version, session startup, graphics backend, software rendering |
| DEBUG | Per-operation outcomes and performance samples |
| TRACE | Additional developer detail needed for a specific diagnosis |

### Configuration

By default, write WARN and ERROR to stderr. Enable local diagnostic files explicitly through settings or `PANELOPE_TRACE=1`. In diagnostics mode, also collect INFO and Panelope DEBUG events unless the user selects another level.

Store persistent options in the existing `settings.json` under `$XDG_CONFIG_HOME/panelope/` (default `~/.config/panelope/`). Add a `diagnostics` object to the settings schema.

| Settings key | Environment override | Default |
| --- | --- | --- |
| `enabled` | `PANELOPE_TRACE` | `false` |
| `level` | `PANELOPE_LOG_LEVEL` | `warn` normally, `debug` in diagnostics mode |
| `directory` | `PANELOPE_LOG_DIR` | `$XDG_STATE_HOME/panelope/logs/` (default `~/.local/state/panelope/logs/`) |
| `max_file_bytes` | `PANELOPE_LOG_MAX_BYTES` | 5,242,880 (5 MiB) |
| `max_files` | `PANELOPE_LOG_MAX_FILES` | 4, including active files |
| `compress_rotated` | `PANELOPE_LOG_COMPRESS` | `true` |

Resolve every field independently in this order: environment variable, settings file, built-in default. Read the configuration once at startup. Missing fields use defaults, including settings created by earlier releases. For invalid values, emit a sanitized warning and use the next valid value by precedence. Require a supported log level, an absolute directory path, and positive size and count limits. Accept `1` and `0` for boolean environment variables. `PANELOPE_TRACE=0` explicitly disables diagnostics.

Environment overrides apply only to the running process. Do not save the effective overridden values back to `settings.json`. Keep these options in the file and environment initially, without adding controls to the settings screen.

### Rotation and compression

Write the active file as uncompressed JSON Lines. Rotate before a write would exceed the configured file size. The default rotation policy retains four logical files across the directory, including active files, with a nominal uncompressed budget of 20 MiB. Delete the oldest closed logs first. Never delete an active log to make room for another session. If the shared limit cannot be satisfied because other instances have active files, suspend file diagnostics and report dropped records.

Compress logs on rotation and normal shutdown with gzip by default using `flate2`. Compression runs outside the UI executor. Use session-specific filenames and coordinate rotation, compression, and retention across application instances. Write compressed output to a temporary file and publish it before removing the original. On compression failure, retain the uncompressed log. Count both compressed and uncompressed closed logs toward retention. Clean up abandoned temporary outputs before creating the first log and during rotation, without removing logs owned by another live instance. The offline summary command must read both JSON Lines and gzip files.

The compression workspace can temporarily consume additional disk space. Keep at most one compression job active per log directory and bound the write queue. If the writer is unavailable or full, continue reader operations, report dropped records on stderr or the next successful diagnostic write, and flush on normal shutdown. Keep stderr available for developers.

The event format is versioned and uses one JSON object per event. Required fields are `schema_version`, `timestamp_us` (UTC Unix epoch microseconds), level, target, event name, and a random process-local session ID. Operation events add an operation ID, book epoch where relevant, and a fixed outcome (`ok`, `error`, `canceled`, or `discarded`). Durations use monotonic time and numeric fields ending in `_us`; byte counts end in `_bytes`. Use explicit fields instead of parsing error message strings.

Paths, filenames, archive entry names, titles, reading history, document content, and raw errors that may include them must be excluded from both sinks. Use fixed error categories and input format, plus transient identifiers for correlation. Page positions and counts are allowed in opt-in diagnostics and should be disclosed as such before sharing. Filter dependency messages at the sink, since their contents are outside Panelope's control. Remove the unconditional displayed-page output. Use restrictive permissions for diagnostic files and support deleting or manually sharing them. No automatic upload, persistent user identifier, crash upload, network collector, or per-user usage analytics is planned.

### Performance measurements

Reuse operation events as metric samples. An offline report over the same JSON Lines file can calculate counts, distributions, and maxima using only complete events. This avoids maintaining a second pipeline or an HTTP metrics endpoint for a desktop process.

| Metric | Definition and collection point |
| --- | --- |
| Book open duration | Start at `Reader::open`, finish when the first requested frame becomes ready. Record enumeration duration separately around `Book::open` |
| Frame ready duration | Measure from `request_pages` to `refresh_visible` when the requested keys become visible |
| Next-frame duration | Measure from the same request to the GPUI next-frame callback. Keep this distinct from actual display latency |
| Decode duration | Measure `LoadedPage::decode` in the background task. Also record queue wait from submission to start, and purpose (visible, prefetch, thumbnail) |
| Directory scan duration | Measure from submission to accepted completion of `scan_directory`, including entry count and outcome |
| Frame cache hit ratio | Count non-empty frame requests with all keys in cache, divided by all non-empty frame requests. Report separately by input format and operation |
| Cache usage | Record main and thumbnail cache bytes and entry counts after insertion, eviction, and clear; record eviction and insertion-rejection counters |
| Operation outcomes | Count failed, canceled, discarded, and successful operations, including stale book epochs and superseded requests |

Use unique operation IDs even when multiple requests refer to the same page. Emit a terminal outcome exactly once for each started operation. Reuse the existing book epoch and request state to distinguish stale completions. A no-op request may be classified separately and excluded from latency distributions. Capture format, rendering backend, resolution, and cache hit as bounded categories. Book and request IDs are correlation fields, not aggregation dimensions.

For latency report sample count, median, p95, maximum, and failures/discards. Separate cache hits from misses, cold from warmed runs, and physical GPU from software rendering. Report unfinished operations and dropped records, and flag incomplete runs. Measure process RSS separately on Linux during controlled tests. Compare RSS and pixel-cache bytes independently, and use GPU profiling tools when investigating texture allocation or frame presentation.

## Implementation and verification plan

1. Add a diagnostics module and initialize logging before the application starts. Migrate error and existing trace events, preserving their meaning. The independent PoC retains its existing text format and verifier. The root package uses the new summary command.
2. Complete operation timing and outcomes at the Reader, cache, bookshelf, thumbnail, and persistence boundaries. Add persistent configuration, environment overrides, the bounded opt-in file sink with gzip rotation, and an offline summary command.
3. Test normal startup without diagnostics, opt-in startup, configuration precedence, invalid and missing settings, write failures, rotation, gzip compression and failure recovery, sensitive fixture paths, concurrent sessions, and cancellation during book switches. Confirm that environment overrides survive only for the running process, that retained logs are readable after rotation, and that both stderr and diagnostic files omit fixture paths and names. Confirm that errors remain visible to the user.
4. Validate on the actual application using synthetic folders, ZIP/CBZ, RAR/CBR, 7z/CB7, and PDF. Exercise cold opening, sequential warm reading, reverse navigation, zoom, rapid switching, thumbnail scrolling, directory scanning, and corrupt inputs. Run on Wayland and X11, including a physical GPU. Compare identical workloads with diagnostics on and off to establish logging overhead.
5. Record reproducible results under [docs/validation](../validation/). Establish latency regression thresholds after gathering baseline distributions on documented hardware. Enforce the existing cache capacity of 256 MiB and thumbnail capacity of 64 images immediately. Investigate sustained RSS growth across long reads and book changes separately.

## Usage

Enable diagnostics for a single launch.

```sh
PANELOPE_TRACE=1 panelope
```

To enable diagnostics persistently, add a `diagnostics` object to the existing settings file.

```json
{
  "diagnostics": {
    "enabled": true,
    "max_file_bytes": 5242880,
    "max_files": 4,
    "compress_rotated": true
  }
}
```

After closing the application, summarize retained logs from the configured directory or pass explicit files or directories.

```sh
panelope --summarize-logs
panelope --summarize-logs /path/to/logs
panelope --summarize-logs first.jsonl second.jsonl.gz
```

[metrics.rs](../../src/metrics.rs) outputs a JSON report containing event and operation counts, cache hit ratios, cache peaks, eviction and rejection counts, and latency distributions. It correlates session and operation IDs and marks incomplete captures when starts, shutdowns, operation outcomes, or records are missing. Retention can truncate the beginning of a capture. Use a larger limit during controlled benchmarks if needed.

The local logger, settings resolution, gzip rotation, and summary command are implemented. See the [verification results](../validation/observability/README.md) for headless startup, gzip rotation, offline reports, and next-frame callbacks on Wayland and X11. Long-running physical GPU regressions and hardware-specific latency baselines remain part of the verification plan.
