# Panelope architecture

English | [日本語](architecture.ja.md)

Panelope is a native Linux comic reader built with Rust, GPUI, and GPUI Kit. The architecture prioritizes responsive page navigation, predictable spread layout, and bounded image caching for local books.

This document describes the implementation in [src/](../../src/). For the research that led to the choice of GPUI, see the [proof of concept](../../poc/gpui-reader/README.md) and [initial release validation](../validation/initial-release/README.md).

## Technology stack

| Area | Implementation |
| --- | --- |
| Language and build | Rust, Cargo |
| Desktop UI and GPU rendering | GPUI, gpui_platform with Wayland and X11 |
| UI components | GPUI Kit, including the title bar and bookshelf tree |
| Image decoding | image, with JPEG, PNG, and WebP support |
| ZIP and CBZ | zip |
| RAR, CBR, 7z, and CB7 | libarchive through a Rust wrapper over its C API |
| PDF | PDFium through pdfium-render |
| Background tasks | GPUI background executor, with a dedicated PDFium thread |
| Persistence | serde and serde_json, using XDG directories |
| Localization | rust-i18n and sys-locale |

[Cargo.toml](../../Cargo.toml) defines the Rust dependencies and pins GPUI and GPUI Kit. The application patches gpui_platform_linux through [vendor/gpui_platform_linux](../../vendor/gpui_platform_linux/) to support external file drops on X11. See the [drag-and-drop validation](../../poc/gpui-reader/validation/drag-drop/README.md).

## Application structure

The application is a single Cargo package. The main window owns a GPUI entity containing a `Reader`. This struct coordinates reading state, input events, file loading, image caching, and the UI.

```mermaid
flowchart TD
    Input["Keyboard, mouse, file drop"] --> UI["GPUI UI"]
    UI --> Reader["Reader"]
    Reader --> Planner["frame::plan"]
    Reader --> Shelf["Bookshelf / Thumbnails"]
    Reader --> Catalog["catalog::adjacent"]
    Reader --> Store["Store"]
    Reader --> Load["Background decode"]
    Load --> Book["Book::read_page"]
    Book --> Files["Image files / ZIP"]
    Book --> Archive["ArchiveReader"]
    Book --> PDF["PdfBook / PDF worker"]
    Load --> Cache["PageCache"]
    Cache --> Reader
    Reader --> Canvas["GPUI canvas / paint_image"]
    Store --> JSON["Settings, library, session JSON"]
```

The source files group responsibilities within the package.

| Module | Responsibility |
| --- | --- |
| [main.rs](../../src/main.rs) | Startup, `Reader`, navigation, frame selection, decoding priorities, zoom and page geometry |
| [ui.rs](../../src/ui.rs) | `ReaderUi`, controls, panels, settings screen, page canvas |
| [book.rs](../../src/book.rs) | Book metadata, page enumeration, sorting, decoding across formats |
| [frame.rs](../../src/frame.rs) | Frame planning from ordered pages and layout settings |
| [cache.rs](../../src/cache.rs) | Display-ready images, cache keys, eviction and texture release |
| [bookshelf.rs](../../src/bookshelf.rs) | Directory tree, lazy scans, selection and reveal |
| [thumbnails.rs](../../src/thumbnails.rs) | Virtualized thumbnail grid and thumbnail cache |
| [catalog.rs](../../src/catalog.rs) | Previous and next book lookup in the parent directory |
| [archive.rs](../../src/archive.rs) | libarchive calls and resource lifetime |
| [pdf.rs](../../src/pdf.rs) | PDFium worker, document lifetime and rasterization |
| [store.rs](../../src/store.rs) | Settings, per-book reading records and session persistence |
| [i18n.rs](../../src/i18n.rs) | Language selection and translation |

The UI, bookshelf, and thumbnail modules extend `Reader` through separate `impl Reader` blocks. They share the same reader state. The frame planner and book model are independent of GPUI, so their behavior can be tested without opening a window.

## GPUI state and rendering

At startup, `main()` creates a platform application, initializes GPUI Kit, loads the store, applies language and theme settings, and opens a window with `Reader::new`.

`Reader` implements GPUI's `Render` trait. The `render` method builds an element tree from the current state through `render_ui`. GPUI handles input dispatch, layout, and painting.

Handlers registered with `cx.listener` receive mutable access to the reader. When a handler changes the state, `cx.notify()` requests a UI update. For example, a page-down key calls `navigate`, which selects the next frame and requests its images. The next render uses the updated state.

The reader's mutable state is managed in the window's GPUI context. Background tasks receive the data they need and return results through `update_in`. A book is shared with those tasks using `Arc<Book>`, Rust's reference-counted pointer.

## Book, page, and frame

Three concepts define reading state.

- A `Book` contains a canonical filesystem path, an ordered list of pages, and a PDF document handle when applicable.
- A page represents one source image or one PDF page. It contains a name, a `PageSource`, and optional dimensions.
- A frame is the set of page positions shown together on the screen. A position refers to a source page and its whole, left, or right part.

The main types in [book.rs](../../src/book.rs) and [frame.rs](../../src/frame.rs) are:

```rust
enum PageSource {
	File(PathBuf),
	ZipEntry(usize),
	ArchiveEntry(usize),
	PdfPage(usize),
}

enum Part {
	Whole,
	Left,
	Right,
}

struct Position {
	page: usize,
	part: Part,
}
```

Internally, page indices start at zero. `Reader.frames` is a `Vec<Vec<Position>>`. The first level is the sequence of frames, and the second level is the list of positions in each frame. `frame_cursor` selects a frame, and `cursor` tracks its first source page.

`frame::plan` receives the landscape flags of the ordered pages, the single-page or spread mode, the reading direction, and a `Layout` with four settings for cover alone, landscape alone, split landscape pages, and spread offset. It computes the complete frame sequence when a book opens or the layout changes.

For example, with a single cover, spread mode, and page 4 being landscape:

| Frame | Source pages | Physical left-to-right positions for RTL |
| --- | --- | --- |
| 1 | 1 | 1 |
| 2 | 2, 3 | 3, 2 |
| 3 | 4 | 4 |
| 4 | 5, 6 | 6, 5 |

A split landscape page produces two successive frames. The right half comes first in right-to-left reading mode, and the left half comes first in left-to-right mode.

Page navigation moves through the frame sequence. Changing layout selects the frame containing the previous source page when possible. The reading direction controls physical placement of a spread and which arrow key advances. File sorting remains in natural ascending order.

## Opening a book and decoding pages

`Reader::open_at` clears the previous book's frames, images, and caches, then calls `Book::open` on a background executor. The reader shows a loading state until the result returns. It applies the default or recorded book settings, builds the frames, and requests the first or resumed frame.

`Book::open` collects the pages and their dimensions before displaying the first frame. `Book::read_page` provides one interface for requesting the image of a page at a target resolution.

| Source | Opening and page access |
| --- | --- |
| Image directory | Enumerates supported image files directly inside the directory |
| Individual image | Opens its parent directory as a book and starts at the selected image |
| ZIP and CBZ | Enumerates image entries, including nested paths, then reads the requested entry by index |
| RAR, CBR, 7z, and CB7 | Enumerates entries through libarchive, then reopens the archive and traverses to the requested entry |
| PDF | Opens a document on the PDF worker, collects page dimensions, and renders requested pages |

Image and archive entries are naturally sorted by name. Archive contents are read into memory without extracting entry paths to the filesystem.

For raster images, `Book::read_page` decodes the image, applies its orientation, and reduces it to the requested maximum edge if necessary. PDF pages are rasterized at the requested size. `LoadedPage::decode` crops the appropriate half for split pages and converts RGBA pixels to the BGRA ordering expected by GPUI's `RenderImage`.

### PDF worker

PDFium is initialized on a dedicated thread in `pdf.rs`. All PDFium objects and API calls stay on that thread. `PdfBook` holds a document ID and a message sender.

The worker accepts `Open`, `Render`, and `Close` commands through a standard Rust channel. Open and render commands return their results through reply channels. Dropping a `PdfBook` sends a close command. The executor can wait for a PDF result while the UI remains available.

## Background work and image caching

The reader prioritizes the visible frame and adjacent frames. The main page decoder and the thumbnail decoder share a single `decoding` flag, so at most one page or thumbnail decode is in flight through this reader at a time. Opening books and scanning directories use separate background tasks.

For forward navigation, the priority order is the current frame, the next frame, the previous frame, and the frame after the next. Backward navigation reverses the surrounding priorities. Thumbnail decoding begins when the main page requests have been processed.

```mermaid
sequenceDiagram
    participant R as Reader (UI context)
    participant C as PageCache
    participant B as Background executor
    R->>R: Select frame and request pages
    R->>C: Check current frame keys
    alt All images cached
        C-->>R: LoadedPage list
    else Missing image
        R->>B: Decode highest priority missing page
        B-->>R: Decode result
        R->>R: Check book epoch and current priorities
        R->>C: Insert relevant result
        R->>R: Refresh visible frame when all pages are ready
    end
    R->>R: Notify GPUI of changes
    R->>B: Decode remaining priority pages
```

### Obsolete work

The reader tracks request generations to handle navigation and book switches while asynchronous work is still running.

- `request` changes when opening a book or requesting pages. The open completion checks that its request is still current.
- `book_epoch` changes on each book open. Decode results from earlier books cannot enter the current cache.
- `open_cancel` is an atomic cancellation flag. Book enumeration checks it when scanning entries.
- A decode can finish after navigation within the same book. The reader accepts its result if the key is still in the current priority list.

The reader lets an in-flight image decode finish and rechecks priorities on completion. This avoids discarding useful prefetched images whenever the user turns a page.

### Cache policy and memory limits

`PageCache` holds display-ready `LoadedPage` values. Its key, `PageKey`, consists of a source page index, target image edge, and page part. The cache belongs to the current book and is cleared on each book open.

The cache uses a 256 MiB budget calculated as width × height × four bytes per image. It evicts least recently used unprotected entries, releasing their GPUI images with `Window::drop_image`. Visible images and higher-priority pages receive protection against eviction.

The input and rendering limits are defined in code.

| Limit | Value |
| --- | --- |
| Image or decompressed archive entry size | 64 MiB |
| Raster decoder maximum width and height | 20,000 pixels each |
| Raster decoder allocation limit requested through image::Limits | 256 MiB |
| Maximum rendered image edge | 4,096 pixels |
| Main page image cache budget | 256 MiB |
| Thumbnail edge and cache capacity | 128 pixels and 64 images |

The main cache budget covers decoded pixel sizes. Total process memory also includes decoder intermediates, book metadata, PDFium resources, thumbnail images, and GPU allocations.

## Page geometry and drawing

`Reader::page_layout` computes a rectangle for each visible image. Spread pages share the same display height, with widths derived from their aspect ratios. The function reverses the physical placement for right-to-left reading and centers the result in the viewer with the current zoom and pan offset.

Fit modes use the available viewer width, viewer height, or original image height. The `gpui::canvas` in `render_ui` paints each rectangle with `Window::paint_image`.

GPUI reports the actual viewer bounds to the reader. `target_render_edge` uses the viewer size, display scale, and zoom to choose a resolution. For original-size mode, it uses the maximum source dimension and zoom. The target edge is rounded up to a multiple of 512 pixels and clamped between 512 and 4,096 pixels.

When resizing or zooming changes the target edge, the reader requests images for the new resolution. The existing frame stays visible until its replacement is ready.

## Bookshelf and thumbnails

The bookshelf uses GPUI Kit's `TreeState` entity. `Bookshelf` stores directory and book nodes, including each directory's scan state. Expanding an unloaded directory schedules a background scan. It skips hidden entries and symlinks, lists directories before book files, and naturally sorts each group.

Node identifiers include a tree generation. When the library root changes, results from older generations are discarded. The reader can also reveal an open book by loading the necessary ancestors of its path.

`catalog::adjacent` scans the current book's parent directory for archive and PDF files and directories containing supported images. It finds the adjacent book in natural order.

The thumbnail panel uses GPUI's `uniform_list` to render a virtualized two-column grid. The reader decodes thumbnails for visible rows, starting near the current page. The thumbnail cache evicts the oldest inserted images outside the visible range. Main page decoding takes priority, and both caches are cleared on each book open.

## History and settings

The store owns three persisted data structures. If an XDG variable does not contain an absolute path, the corresponding fallback directory under the user's home is used.

| XDG location | Fallback path | Contents |
| --- | --- | --- |
| XDG_CONFIG_HOME | ~/.config/panelope/settings.json | Language, theme, default layout, restoration options and autoplay interval |
| XDG_DATA_HOME | ~/.local/share/panelope/library.json | History, bookmarks and per-book reading records |
| XDG_STATE_HOME | ~/.local/state/panelope/session.json | Last book, library root and window state |

Each file is serialized independently to JSON. `Store` writes to a temporary file in the same directory and renames it to the destination. Missing or unreadable files fall back to default values, with read errors logged.

Reading records are keyed by the book's canonical path. A record stores the source page name, occurrence number for duplicate names, fallback index, page part, layout settings, fit mode, reading direction, and completion status.

Opening a book normally starts at the first page or the explicitly selected image. Resuming a book or restoring a session uses the saved page name and occurrence. If the page has disappeared, the reader clamps the fallback index to the current page range. Recorded book settings apply on both normal open and resume.

Reading records update when requesting a frame. The session tracks the last opened book, the selected library root, and captured window bounds.

## Error handling and verification

Book opening and page decoding return Rust `Result` values. The reader logs detailed errors and displays localized messages for failed opens, visible-page decode failures, and cache insertion failures. Failed prefetches and thumbnails can be skipped without preventing the current frame from being displayed.

Unit tests in `frame.rs`, `book.rs`, `store.rs`, and `i18n.rs` cover frame grouping, source ordering and decoded pixels, persistence, and translation catalogs. The [initial release validation](../validation/initial-release/README.md) records application-level checks for navigation, display, drag and drop, PDF, and packaging.

For changes to the UI, see the [UI design](ui-design.md). For localization, see the [internationalization design](i18n.md).
