# NeeView internal design

English | [日本語](02-architecture.ja.md)

The commit under study is [686a433](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa). The following diagrams show the main responsibilities and processing sequences identified in the source.

## Technology stack

| Area | Technologies |
| --- | --- |
| Application | C#, .NET 10, WPF (net10.0-windows), Windows x64 |
| UI state | XAML, CommunityToolkit.Mvvm, property change notifications, commands |
| Compression | .NET ZIP, SevenZipSharp, Susie |
| Images | WPF and WIC, PhotoSauce.MagicScaler, libwebp, SharpVectors |
| PDF and video | PDFium, Windows Runtime PDF, VLC, WPF media processing |
| Data | JSON, SQLite (thumbnail and other caches), configuration objects |
| Extensions | Jint JavaScript engine, out-of-process integration with Susie |
| OS integration | Win32 API, NeeView.Interop, Windows shell features |

The sources are [NeeView.csproj](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/NeeView.csproj) and the respective modules. WPF coordinates and image types, and Windows file operations appear throughout the implementation. The Ubuntu version adopts the domain model and processing concepts, replacing these OS-specific operations with those of its selected toolkit and libraries.

## Domain model

| Class | Responsibility | Concepts applicable to the implementation |
| --- | --- | --- |
| BookAddress | Location specified by the user, resolution of the book to open and starting page | Distinguish the book identifier from the starting page |
| Archive / ArchiveEntry | Container and its entries | Use the same reading interface for ZIP and the filesystem |
| ArchiveEntryNode | Page candidate in a hierarchy with a parent entry | Logical location within nested archives |
| BookSource | Page collection, collection source, memory management | Book I/O and data ownership |
| Book | Open book, settings, current page, table of contents | Reading session |
| BookPageCollection | Page sorting, search, and position | Manage the sorted array independently |
| Page / PageContent | Original page and its content | Metadata and image loading |
| PagePosition / PageRange | Position and range within a page in half-page units | Shared navigation for spreads and split images |
| PageFrame / PageFrameElement | Collection of displayed pages and crop region | Separate original images from display composition |
| BookMemento | Book state that can be saved and restored | Persist reading position and display settings |

The reference directories are [Book](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book), [Archiver](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Archiver), [Page](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Page), and [PageFrames](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/PageFrames).

## Opening a book

```mermaid
flowchart TD
    Input["File selection / drop / command"] --> Hub["BookHub.RequestLoad"]
    Hub --> Engine["BookHubCommandEngine"]
    Engine --> Load["BookHub.LoadMainAsync"]
    Load --> Address["BookAddress.CreateAsync"]
    Load --> Setting["BookMementoTools"]
    Address --> Factory["BookFactory.CreateAsync"]
    Setting --> Factory
    Factory --> Source["BookSourceFactory.CreateAsync"]
    Source --> Entry["ArchiveEntryCollection"]
    Entry --> Manager["ArchiveManager"]
    Manager --> Backends["Folder / ZIP / 7z / PDF / Media"]
    Entry --> Pages["PageContentFactory → Page"]
    Pages --> Sort["BookPageCollection.Initialize"]
    Sort --> Book["BookSource → Book"]
    Book --> Event["BookChanged notification"]
```

1. BookHub receives the load request and processes it asynchronously through command execution.
2. It remembers the existing book's state and releases the old book.
3. BookAddress determines the book's location and starting entry. BookMementoTools creates the book settings from saved state and other information.
4. BookSourceFactory gathers archive entries and uses PageContentFactory to create content for each page.
5. It initializes BookPageCollection using the sort and search criteria and builds BookSource.
6. BookFactory creates Book and its initial position. BookHub registers the new book and issues a BookChanged notification.
7. A change notification is also issued when entries are missing or opening fails. The loading indicator is dismissed at the end.

There is no need to decode all pages at this stage. The current page and necessary adjacent pages pass to subsequent loading operations.

References [BookHub.cs#L446](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/BookHub/BookHub.cs#L446), [BookSourceFactory.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookSourceFactory.cs), and [BookFactory.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookFactory.cs).

## Archives and sorting

ArchiveManager selects a backend based on the extension and hints. ArchiveEntryCollection gathers entries within the specified scope.

There are three collection scopes. CurrentDirectory covers the specified directory, IncludeSubDirectories includes child directories within the current archive, and IncludeSubArchives also includes child archives. Recursion settings can differ between folders and archives.

BookPageCollectMode filters entries to include images only, images and books, or other files as well. Each page has a corresponding PageContent type.

BookPageSort sorts pages by file name, type, time, size, random order, or registration order. PageComparer splits names and compares them using NaturalSort.Compare. This supports natural ordering of file names with numeric parts, such as 1.jpg, 2.jpg, 10.jpg. Random ordering uses a seed that can be saved.

References [ArchiveEntryCollection.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Archiver/ArchiveEntryCollection.cs), [ArchiveManager.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Archiver/ArchiveManager.cs), and [PageComparer.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/PageComparer.cs).

## Page position and spreads

NeeView's PagePosition represents a page index and a half-page position in a single integer. For ordinary non-negative indices, value = index × 2 + part (where part is 0 or 1). PageRange represents a range of these positions.

| Original image | PagePosition range |
| --- | --- |
| Entire page 0 | 0 through 1 |
| First half of page 1 | 2 |
| Remaining half of page 1 | 3 |
| Spread consisting of pages 2 and 3 | 4 through 7 |

When an image is split, the physical left/right placement of each half depends on the reading order. An ordinary single page consumes both parts at once, allowing single pages, spreads, and split pages to share the same position representation for navigation.

PageFrameFactory.CreatePageFrame constructs display elements based on the navigation direction and starting position.

- In single-page mode with landscape splitting enabled, landscape images are displayed one half at a time.
- In spread mode with separate landscape pages enabled, a landscape starting image is displayed alone.
- Create a single-page frame if the next candidate page does not exist, is landscape, or meets the conditions for displaying the cover or last page alone.
- For static spread settings, determine whether a second page is needed from the parity of the page index and cover settings.
- Insert dummy pages as necessary. When pairing two pages, compute the display sizes and arrange them in reading order.

PageFrameBox and related Container classes manage on-screen frame arrangement, scrolling, and the visible area. BookPageMoveControl is the entry point for navigation, and BookPageTerminator handles reaching either end.

References [PagePosition.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/PagePosition.cs), [PageRange.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/PageRange.cs), and [PageFrameFactory.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/PageFrames/PageFrameFactory.cs).

## Loading, rendering, and memory

```mermaid
flowchart LR
    Frame["PageRange to display"] --> Loader["BookPageLoader"]
    Loader --> Jobs["JobClient / JobEngine"]
    Jobs --> Content["Page.LoadContentAsync"]
    Content --> Map["ViewSourceMap"]
    Map --> VS["ViewSource / PictureSource"]
    VS --> VC["ViewContent"]
    VC --> Display["PageFrameContainer / MainView"]
    Content --> Pool["BookMemoryService / MemoryPool"]
    VS --> Pool
    Pool -. "Prefetch according to available capacity" .-> Loader
```

BookPageLoader cancels obsolete requests when a new loading request arrives. It prioritizes the current range, then the next page in the navigation direction, then the previous page in the opposite direction, followed by the remaining prefetch work. During prefetching, it checks memory, rebuilds frames after loading the data, and prepares ViewSource as well. PageContentState tracks displayed and prefetched content.

BookMemoryService manages MemoryPool for each owner of image data and releases memory with consideration for distance from the page position and memory lock state. Page and thumbnail loading are independent processes. The implementation gives different priorities to displayed and prefetched images.

The initial PerformanceConfig values are 200 MB of cache, 4 workers, 5 prefetched pages, maximum image processing dimensions of 4096×4096, and 1000 MB of memory for pre-extracting solid archives. These are configuration values. No actual memory consumption or page transition times were measured.

References [BookPageLoader.cs#L159](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/BookPageLoader/BookPageLoader.cs#L159), [BookMemoryService.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookMemoryService.cs), [PerformanceConfig.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Config/PerformanceConfig.cs), and [JobEngine](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/JobEngine).

## Input, configuration, and persistence

Command definitions are in Command/Commands and are bound to inputs through CommandTable and RoutedCommand-related mechanisms. The same function can be assigned to keys, mouse gestures, touch input, and scripts.

Config/ contains configuration types for different purposes. In addition to the book path and current page name, BookMemento includes the page display mode, reading order, split and spread flags, sorting, and other state. Matching the saved page name against book entries allows the same image to be identified again even after the sort order changes.

SaveDataProfile defines file names such as UserSetting.json, History.json, and Bookmark.json. SaveData handles reads and writes, recovery on failure, and saving history and bookmarks according to settings. ThumbnailCacheDatabase handles thumbnails.

References [CommandTable.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Command/CommandTable.cs), [BookMemento.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookMemento.cs), [SaveData.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/SaveData/SaveData.cs), and [ThumbnailCacheDatabase.cs](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Database/ThumbnailCacheDatabase.cs).

## Starting points for revisiting the source

| Topic | Source paths |
| --- | --- |
| Application initialization | NeeView/App.xaml.cs |
| Main view | NeeView/MainView/MainView.xaml, MainViewViewModel.cs |
| Book loading | NeeView/BookHub/BookHub.cs, Book/BookFactory.cs |
| Archives | NeeView/Archiver/Archive.cs, ZipArchive.cs, SevenZipArchive.cs |
| Nesting and extraction | NeeView/Archiver/ArchiveEntryCollection.cs, ArchiveEntryExtractorService.cs |
| Image loading | NeeView/Page/BitmapPageContentLoader.cs, PictureSource/BitmapPictureSource.cs |
| Spread composition | NeeView/PageFrames/PageFrameFactory.cs |
| Rendering transforms | NeeView/PageFrames/ContentTransformControl.cs, ContentSizeCalcurator.cs (original file name) |
| Display management | NeeView/PageFrames/PageFrameBox.cs, PageFrameContainerCollection.cs |
| History and bookmarks | NeeView/BookHistory/, Bookamrk/ (original directory name) |
| Bookshelf | NeeView/SidePanels/Bookshelf/ |
| Tests | NeeView.UnitTest/PagePositions.cs, NatualComparer.cs (original file name), SingleJobEngineTest.cs, FileTreeTest.cs |

The tests are useful references for position arithmetic, natural-order comparisons, job processing, and file trees. No tests were run during this research.
