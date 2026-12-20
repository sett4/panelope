# NeeView feature reference

English | [日本語](01-features.ja.md)

This reference covers v46.3. The [official user guide](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/docs/ja-jp/userguide.md) and [README](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/README.md) provide the interaction specifications. The source confirms detailed behavior.

## Basic reading experience

Users drop an image, folder, or archive, or select it from the bookshelf. Folders and archives are treated as books, and the images in them become pages. The keyboard, mouse, and page slider operate the same book.

| Area | Current features |
| --- | --- |
| Book selection | File and folder drops, bookshelf, address bar, history, bookmarks |
| Page navigation | Next and previous, one-page navigation, first and last, selected page, random page, navigation by folder |
| Book navigation | Previous and next book, parent and child book, backward and forward in reading history, reload |
| Reading direction | Right-to-left and left-to-right |
| Display | Single page, spread, separate first and last pages, separate landscape pages, splitting landscape images into left and right halves |
| Last page | Stop, next book, loop, seamless loop, confirmation dialog |
| Sorting | Ascending or descending by name, type, modification date, or size, random order, playlist registration order |

Sources are [BookPageMoveControl](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/BookOperation/BookPageMoveControl.cs), [BookPageSort](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookPageSort.cs), and [PageEndAction](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/BookHub/PageEndAction.cs).

## File formats

| Type | Support |
| --- | --- |
| Still images | JPEG, PNG, BMP, GIF, TIFF, WebP, ICO, SVG, and formats available through WIC |
| Comic archives | ZIP and CBZ, RAR and CBR, 7z and CB7, LZH, and others |
| PDF | Page-by-page display |
| Video and animation | Video books, GIF, APNG, animated WebP, and video playback through VLC |
| Nesting | Gathering subfolders, directories within archives, and nested archives |
| Playlists | .nvpls files containing pages from multiple books |
| Extensions | Susie plugins |

Actual image format support depends on OS codecs, settings, and plugins. The user guide lists password-protected archives as unsupported. The file type creation process is in [PageContentFactory](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Page/PageContentFactory.cs).

## Image display and controls

| Feature | Details |
| --- | --- |
| Fit | Actual size, fit entire image, cover the screen, size-based, height-based, and width-based fit |
| Zoom and pan | Zoom images and drag to adjust position |
| Rotation | Rotation controls and automatic rotation settings |
| Magnifier | Temporary magnification by press and hold. Adjust magnification with the mouse wheel |
| Display area | Fullscreen and a separate main-view window |
| Image correction | Color and level adjustments, resize filters, trimming, and others |
| Automatic controls | Slideshow and scrolling |
| Input | Key bindings, mouse gestures, and touch gestures |

[PageStretchMode](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/PageStretchMode.cs) defines fit modes. Transform implementations are concentrated in [PageFrames](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/PageFrames).

## UI structure

| UI | Role |
| --- | --- |
| Main view | Display the current page |
| Bookshelf | Select folders and archives, and open another book |
| Page list | Select a page in the current book |
| Slider and filmstrip | Check progress and jump using thumbnails |
| Address bar | Display location, navigate history, reload, and switch book settings |
| History | Recall previously opened books. Also mark books as previously viewed in the bookshelf |
| Bookmarks | Save and recall books. Also indicate bookmark status in the bookshelf |
| Playlists | Register favorite pages and read them as a new book |
| Navigator | View the whole image and current visible area |
| Information display | Display information about the current page |
| Effects | Adjust image display corrections |

Side panels support docking and independent windows. Themes, menus, and command settings are also configurable.

## Settings and extensibility

Per-book state records the page name, display mode, reading order, landscape-image handling, recursion, sorting, automatic rotation, base scale, and effect profile. [BookMemento](https://github.com/neelabo/NeeView/blob/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Book/BookMemento.cs)

Many features are available as commands. Command shortcuts, gestures, parameters, and context menus are configurable. Scripts can extend commands. [Command](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Command)

File operations, image export, printing, backup, and import are also supported. See [Command/Commands](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/Command/Commands) and [SaveData](https://github.com/neelabo/NeeView/tree/686a43362dc4b3c9f2ea014240dbba2d0e9fbcaa/NeeView/SaveData) for the corresponding commands and related modules.
