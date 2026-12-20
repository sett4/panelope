# Panelope technology and architecture

English | [日本語](architecture.ja.md)

> This proposal assumes GTK4, based on the initial comparison. Subsequent [GPUI technical validation](README.md#technical-validation) made GPUI + GPUI Kit a strong candidate for the actual implementation. The domain design remains useful independently of the UI framework.

## Recommended stack

For a local desktop application that runs primarily on Ubuntu and makes comics of several hundred pages comfortable to read, the first candidate is **Rust + GTK4**.

| Area | Candidate |
| --- | --- |
| Language and build | Rust stable, Cargo |
| Desktop UI | GTK4 (gtk4-rs), libadwaita if needed |
| Image rendering | GTK widget snapshot, GDK Texture |
| Image loading | image crate with JPEG, PNG, and WebP enabled |
| ZIP and CBZ | zip crate, loading individual entries |
| PDF | PDFium + pdfium-render (validated in the GPUI PoC) |
| RAR and 7z | libarchive ([independent technical validation](../../poc/gpui-reader/validation/archives/README.md) completed) |
| Asynchronous work | Fixed number of workers and bounded channels |
| Settings | JSON using serde, XDG_CONFIG_HOME |
| History | JSON, XDG_DATA_HOME |
| Session | JSON, XDG_STATE_HOME |
| Thumbnails | On-demand disk cache, XDG_CACHE_HOME |
| Distribution | Cargo during development, AppImage and Flatpak bundles on GitHub Releases |

Settings, reading records, and sessions are currently stored as JSON. Consider SQLite if advanced searches or concurrent updates from multiple processes become necessary.

The supporting official references are the [GTK4 guide for gtk4-rs](https://gtk-rs.org/gtk4-rs/git/book/), [GTK rendering API](https://docs.gtk.org/gtk4/method.Snapshot.append_texture.html), [zip::ZipArchive](https://docs.rs/zip/latest/zip/read/struct.ZipArchive.html), [image::Limits](https://docs.rs/image/latest/image/struct.Limits.html), [rusqlite](https://docs.rs/rusqlite/latest/rusqlite/), and [XDG Base Directory Specification](https://specifications.freedesktop.org/basedir/latest/).

## Comparison with other technologies

This design judgment considers feature feasibility, distribution, and implementation cost. It does not rank the technologies by measured performance.

| Technology | Advantages | Considerations |
| --- | --- | --- |
| Rust + GTK4 | Good integration with Ubuntu. One language for image buffer ownership and parallel processing | Learning GTK-specific UI patterns and Rust |
| Python + PySide6 | Rapid prototyping with Qt Graphics View for zoom, rotation, and layout | Verify Python and Qt ownership boundaries and distribution |
| Rust + Tauri + TypeScript | Reuses web UI development experience. Rust can handle loading | Image transfer between WebView and Rust, caches and memory management on both sides |
| C++ + Qt6 | Rich rendering API and native GUI toolkit | C++ development and memory management overhead |

GTK handles UI on the main thread. GdkTexture is an immutable image object and suits displaying image data generated on another thread. Qt provides display transformations in QGraphicsView. Tauri has a process model based on Rust and WebView. This application prioritizes managing image processing and display in the same language.

References include [GTK threading](https://docs.gtk.org/gtk4/section-threading.html), [GdkTexture](https://docs.gtk.org/gdk4/class.Texture.html), [Qt Graphics View](https://doc.qt.io/qt-6/graphicsview.html), and [Tauri Architecture](https://v2.tauri.app/concept/architecture/).

Slint was another Rust GUI candidate. The comparison selected GTK4 as the first candidate. Slint's suitability remains unverified.

PySide6 is also a strong option for developers who are most experienced with Python and want a usable personal application first. GTK4 is the choice when learning Rust or long-term maintenance is a priority.

## Processes and modules

Start with a single Cargo package for the desktop application. The UI owns session and rendering state. Workers handle I/O and decoding. Keep the core independent of GTK.

```mermaid
flowchart TD
    Widget["GTK4 UI"] -->|"Action"| Controller["ReaderController"]
    Controller --> Domain["Book / Page / FramePlanner"]
    Controller --> Catalog["BookCatalog"]
    Catalog --> Source
    Controller -->|"LoadRequest"| Worker["Loading workers"]
    Worker --> Source["DirectorySource / ZipSource / PdfSource"]
    Worker --> Decoder["ImageDecoder"]
    Worker -->|"LoadResult"| Controller
    Controller --> Cache["ImageCache"]
    Controller --> Store["ReadingStore"]
    Cache --> Widget
    Domain --> Widget
```

```text
src/
  main.rs       # GTK startup and dependency construction
  app.rs        # Actions and session management
  catalog.rs    # Book list, previous and next book
  domain/
    book.rs     # BookId, PageId, Book
    frame.rs    # Spread calculation and position
    settings.rs # Reading order and display settings
  source/
    mod.rs      # Common input boundary
    directory.rs
    zip.rs
    pdf.rs        # PDF page source
  loader.rs     # Loading requests, priority, cancellation
  image.rs      # Metadata and decoding
  cache.rs      # Memory usage and eviction order
  store.rs      # Settings and history
  ui/
    window.rs
    reader.rs
    bookshelf.rs
```

This structure is a proposal and has no implementation yet. Avoid introducing more abstractions until both folder and ZIP support work. Keep dependencies directed so the domain can be extracted into a separate crate when needed.

| Module | Responsibility |
| --- | --- |
| ReaderController | Open, close, navigate pages, change display settings, represent busy state, report failures |
| BookCatalog | List books in the current parent directory, navigate to previous or next book |
| BookSource | Enumerate pages, generate page images at the requested resolution, release container resources |
| FramePlanner | Generate display frames from sorted pages and display settings |
| PageLoader | Decode requests, prioritization, cancellation, loading failures |
| ImageDecoder | Read format-specific information and decode images |
| ImageCache | Byte-based capacity management, protect displayed data, evict unused data |
| Renderer | Size calculations, placement, zoom, pan, rendering |
| ReadingStore | Save and restore per-book state, history, and application settings |

Implement FramePlanner and page ordering as functions independent of the UI and archive libraries. Initially, avoid adding class hierarchies or job plugins. Route both folder and ZIP input through the same processing steps.

## Core types

```rust
struct Book {
    id: BookId,
    pages: Vec<Page>,
}

struct Page {
    id: PageId,
    dimensions: Option<Dimensions>,
}

struct PagePosition {
    page_id: PageId,
    part: PagePart,
}

enum PagePart {
    Whole,
    FirstHalf,
    SecondHalf,
}

enum ReadingDirection {
    LeftToRight,
    RightToLeft,
}

enum DisplayMode {
    Single,
    Spread,
}

struct Frame {
    elements: Vec<PagePosition>,
}

enum ReaderState {
    Empty,
    Opening { request_id: RequestId },
    Ready(ReadingSession),
    Failed { error: ReaderError },
}
```

Book contains metadata for pages sorted in natural order. A Frame always references pages in the Book. ReadingDirection determines their left and right placement. ReadingSession is the sole owner of the current position and book settings. Modeling ReaderState as an enum makes it harder to represent contradictory states, such as requesting a reading position during loading.

## Data model

A language-independent data specification corresponding to the core Rust types.

```text
BookId
  path: canonical absolute filesystem path

PageId
  ImageEntry { entryPath, occurrence }
  PdfPage { pageIndex }

Page
  id: PageId
  byteSize: optional integer
  dimensions: optional (width, height)
  modifiedAt: optional timestamp

Book
  id: BookId
  pages: ordered list of Page

BookSettings
  readingDirection: RTL | LTR
  displayMode: Single | Spread
  coverAlone: boolean
  landscapeAlone: boolean
  splitLandscape: boolean
  sortOrder: NaturalAscending | NaturalDescending

PagePosition
  pageId: PageId
  part: Whole | FirstHalf | SecondHalf

Frame
  elements: ordered list of (PageId, part)
  visualOrder: derived from readingDirection

ReadingSession
  sessionId: integer
  book: Book
  currentPosition: PagePosition
  settings: BookSettings
```

PageId is a logical identifier within a book. Even when adding file formats, the loader should retrieve an entry using its PageId. Distinguish multiple ZIP entries with the same name by their occurrence number. When adding nested archives, extend the identifier to an entry chain. PDF identifiers use the zero-based page number in the document.

Linux filesystems may be case-sensitive. Do not convert all paths to lowercase during normalization. Logical archive paths do not follow the host directory's path rules.

## Input and decoding

The BookSource boundary handles page enumeration and rendering given a page ID and target resolution. Folders and ZIP files require loading and decoding images, while PDFs require rasterizing pages. CBZ is a ZIP archive for comics, so it uses the same implementation as ZIP. ZipArchive's by_index supports random access. Verify how the actual library enumerates and reads entries with identical names. Avoid relying on full ZIP extraction.

Add RAR and 7z to the same boundary when needed. Solid compression may require sequential extraction, so evaluate pre-extracting a limited range and temporary caches. [libarchive](https://libarchive.org/).

Dedicated workers decode images while limiting width, height, decompressed bytes, and memory during decoding. Use the image crate's Limits as well. GTK's direct image-loading APIs expect trusted images such as packaged application assets. Process comic images with a separate decoder. A decoded RGBA buffer can be passed to GdkMemoryTexture with the specified format and stride. See [GdkMemoryTexture](https://docs.gtk.org/gdk4/ctor.MemoryTexture.new.html) and [GdkTexture](https://docs.gtk.org/gdk4/class.Texture.html).

## Common interface for input formats

```text
openBook(path) -> BookSource | OpenError
BookSource.listPages(recursive) -> list<Page>
BookSource.renderPage(PageId, targetSize, cancelToken) -> decoded image
BookSource.close()
ImageDecoder.readMetadata(stream) -> dimensions and image format
ImageDecoder.decode(stream, targetSize, cancelToken) -> decoded image
```

When a user selects an image directly, open its parent folder and select that image as the starting page. For ZIP, enumerate entries from the central directory or equivalent structure and extract only the required pages. Include subdirectories within ZIP archives from the initial implementation.

Natural-order sorting splits path components into numbers and strings for comparison. If these compare equal, use the original complete entry name and occurrence number to establish the order. Tests define the expected ordering for differences in case, leading zeros, and digit counts.

Avoid using archive entry names directly as output paths. Read streams where possible and limit the number of entries, decompressed bytes, image dimensions, and concurrent loads. If temporary extraction becomes necessary, confine it to a managed temporary directory.

## PDF support

Enumerate PDF pages in document order and rasterize them individually. Image-only PDFs and PDFs containing text or vectors go through the same rendering process. Render at an appropriate resolution for the screen on initial display, and rerender at a higher resolution as needed when zooming in. Single-page and spread views, page navigation, history, and cache use the same existing processing.

The first candidate is PDFium with the Rust binding `pdfium-render`. Verify how to distribute the native library on Linux and serialize PDF rendering on a dedicated worker. Avoid rasterizing every page in advance. See the [PDF page rendering API](https://docs.rs/pdfium-render/latest/pdfium_render/prelude/struct.PdfPage.html) and [pdfium-render thread safety](https://docs.rs/pdfium-render/latest/pdfium_render/).

The [PDF technical validation](../../poc/gpui-reader/validation/pdf/README.md) used PDFium 8179 and pdfium-render 0.9.8, handling documents and rendering on a dedicated thread. It validated PDF cache keys based on page number and rendering resolution, with updates to higher resolution when zooming in.

Initial PDF support covers page display, zoom, spreads, and saving the reading position. Consider PDF editing, OCR, and text search according to demand. Promote PDF support to P0 if users frequently read PDFs.

## Spread calculation

The initial implementation calculates a stable sequence of frames from sorted pages. To prevent page pairings from changing when moving forward or backward, reuse the same frame sequence for the same settings and page information.

1. In single-page mode, create a frame for each page. If splitting is enabled, create two frames for each landscape image.
2. In spread mode, display the first page alone when the cover-alone setting is enabled.
3. Display landscape images alone when the landscape-alone setting is enabled.
4. Pair the remaining portrait images in consecutive groups of two. If the next image meets the conditions for displaying alone, display only the current image.
5. Display any final unpaired page on its own.

The example assumes source pages 1, 2, 3, 4, 5, and 6, with page 4 in landscape orientation and cover-alone enabled.

| Frame | Source pages | RTL physical placement (left, right) | LTR physical placement (left, right) |
| --- | --- | --- | --- |
| 1 | 1 | Alone | Alone |
| 2 | 2, 3 | 3, 2 | 2, 3 |
| 3 | 4 | Alone | Alone |
| 4 | 5, 6 | 6, 5 | 5, 6 |

Initially, determine landscape orientation by whether the width exceeds the height after EXIF rotation. Metadata determines image dimensions. Treat pages with unknown dimensions as single pages temporarily. Recalculate frames when loading establishes the dimensions, keeping the current PageId. Another option is to load lightweight metadata for the entire book to establish the initial order.

When switching display modes, select the frame containing the current source page again. Spread parity correction can be added later.

## Zoom and rendering

Let viewportWidth and viewportHeight represent the display area, and imageWidth and imageHeight represent the size of the image to display. The fit-to-window scale is min(viewportWidth / imageWidth, viewportHeight / imageHeight). The actual-size scale is 1, fit-to-width uses the horizontal ratio, and fit-to-height uses the vertical ratio. For spreads, first align the two images to the same displayed height or equivalent basis, then use their combined width to calculate the scale.

User zoom is a multiplier relative to this base scale. Store it separately from the view's pan position. Avoid decoding an image again on every redraw. Load a higher-resolution image only when necessary. Cursor-centered zoom is a candidate for future development.

## Concurrency and memory management

- The GTK main thread updates the session. Workers receive only loading request data.
- Attach session ID, display request ID, and page ID to worker requests and results. Cancel work for the old session when switching books. Compare the session and display request IDs immediately before rendering results to avoid displaying data from a different request.
- Prioritize the displayed pages, then process the next frame, previous frame, and thumbnails in that order. Bound the worker count, queue length, and in-progress loading budget.
- Cache decoded images and textures, protect the displayed frame, and evict distant pages. Measure cache lifetime and temporary buffer volume separately.
- A 4000 × 6000 RGBA8 image takes approximately 91.6 MiB, or approximately 183 MiB for two images in a spread. Start with a 256 MiB cache and adjust the decoding resolution, downscaling, and prefetch range. These figures are calculated from pixel counts and do not represent measured memory consumption.
- Start with a fixed number of threads because the main tasks are CPU decoding and local file reads. Decide whether to introduce a broader asynchronous runtime when a need arises.

Manage the cache by image size (width × height × bytes per pixel) and estimated UI/GPU cost if needed. Use bytes as the unit and exempt the currently displayed image from eviction. If one displayed image exceeds the limit, stop prefetching and prioritize downscaling to the resolution needed for display.

Candidate initial values are 256 MiB, prefetching one previous and two next frames, and two concurrent decodes. These are starting points for adjustments in the actual application. Cache keys include BookId, PageId, book modification information, and target resolution.

## History and settings

Use XDG directories on Ubuntu.

| Location | Contents |
| --- | --- |
| XDG_CONFIG_HOME/panelope/settings.json | Application-wide settings and default display settings |
| XDG_DATA_HOME/panelope/library.json | History, per-book resume position, reading progress and settings, bookmarks |
| XDG_STATE_HOME/panelope/session.json | Previous bookshelf root, opened book, window state |
| Under XDG_CACHE_HOME | Regenerable thumbnails and similar data |

When a file changes, write its contents as JSON to a temporary file and replace the original in the same directory. Save settings, reading records, and session independently of one another.

History stores the book path, PageId, split position, last reading time, book settings, and completion state. Opening a book normally starts from the beginning. An explicit resume action uses the saved position. If the book contents have changed and the saved page cannot be found, clamp the previous position to the valid range. If that position is also unavailable, open from the beginning. If a book no longer exists, keep its history entry and show an error when selected.
