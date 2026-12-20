# Panelope design documents

English | [日本語](README.ja.md)

Panelope is a lightweight comic reader for Ubuntu. Its name combines "panel", a comic frame, and the name Penelope. This directory records the requirements, design, and implementation plan.

New design documents use English as the primary language. Where a Japanese translation is available, its file uses the `.ja.md` suffix. See [Contributing](../../CONTRIBUTING.md) for the language policy.

## Documents

| Document | Purpose |
| --- | --- |
| [Requirements](requirements.md) | Functional requirements, priorities, and controls |
| [UI design](ui-design.md) | Interface design and layout |
| [Architecture](architecture.md) | Technology choices, modules, domain model, concurrency, and persistence |
| [Internationalization](i18n.md) | Language selection, translation resources, and verification |
| [Logs and metrics](observability.md) | Current diagnostics, structured logging, performance measurements, and verification |
| [Implementation plan](implementation-plan.md) | Technical validation, implementation sequence, acceptance criteria, and tests |

## Technical validation

See also the [initial release acceptance tests](../validation/initial-release/README.md) and [research notes](../research/README.md).

The [GPUI comic reader proof of concept](../../poc/gpui-reader/README.md) tested basic controls on Ubuntu. [Prefetching and image caching](../../poc/gpui-reader/validation/README.md) tested page transitions and memory use on a physical GPU. [PDF validation](../../poc/gpui-reader/validation/pdf/README.md) covered reading with PDFium, zoom redraws, and prefetching scanned PDFs. [Bookshelf validation](../../poc/gpui-reader/validation/bookshelf/README.md) covered lazy directory traversal, book selection, and scrolling through 2,500 items with GPUI Kit's Tree.

| Area | Report |
| --- | --- |
| Virtual thumbnail grid and cache | [Thumbnails](../../poc/gpui-reader/validation/thumbnails/README.md) |
| External file import | [Drag and drop](../../poc/gpui-reader/validation/drag-drop/README.md) |
| Fullscreen, HiDPI, and resizing | [Display](../../poc/gpui-reader/validation/display/README.md) |
| Reading individual pages from CBR and CB7 | [RAR and 7z](../../poc/gpui-reader/validation/archives/README.md) |

## Design priorities

- Treat directories, CBZ archives, and ZIP archives as books with the same reading controls.
- Separate source pages from rendered frames, which may be single pages, spreads, or halves of an image.
- Manage reading order, file sorting, and left/right display positions independently.
- Prioritize the visible pages, prefetch nearby pages, and reevaluate priorities and discard obsolete results when changing pages or books.
- Store reading positions per book using page identifiers.

The implementation uses Rust, GPUI, and GPUI Kit. The [architecture document](architecture.md) describes the current implementation. The main design priorities are opening books, turning pages, displaying spreads, and resuming reading.
