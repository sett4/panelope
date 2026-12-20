# Diagnostics verification

English | [日本語](README.ja.md)

The [diagnostics design](../../design/observability.md) defines the logging schema, configuration, retention, and metrics.

Run the application tests and headless smoke test from the repository root.

```sh
cargo test --locked
cargo build --locked
python3 docs/validation/observability/verify.py
```

The smoke test creates synthetic PNG images and separate XDG configuration, data, and state directories. It verifies that a book is loaded, the environment overrides the file retention setting without changing persistent settings, rotated logs are gzip-compressed, the summary command reads the retained files, and the fixture names appear in neither logs nor stderr. It also verifies that explicitly disabling diagnostics overrides the settings file and still reports open failures on stderr.

## Verification results

- Rust unit tests passed, including configuration precedence, rotation, compression failure, shared retention, event filtering, and metric aggregation.
- The headless application smoke test passed.
- An independent GNOME Wayland session with a virtual monitor and software rendering produced a next-frame callback.
- A separate authenticated rootful Xwayland server inside an independent Wayland session produced an X11 next-frame callback.

These display tests used synthetic image folders. Long-running physical GPU tests, books of other formats, diagnostics overhead, and latency regression baselines remain open validation work.
