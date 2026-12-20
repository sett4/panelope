# Requirements and feature scope

English | [日本語](requirements.ja.md)

Panelope's functional requirements and scope for the initial release. Detailed interaction specifications will be considered during implementation.

## Goals and scope

Build a lightweight comic reader that can serve as an everyday alternative to NeeView on Ubuntu. The developer's own daily reading experience guides the features and usability.

Users should be able to open local comic folders and archives, read in natural page order and the appropriate reading direction, move between volumes, and resume reading where they left off. Image processing should not freeze the UI even for books with hundreds of pages.

| Priority | Feature | Rationale |
| --- | --- | --- |
| P0 | Folders, image files, ZIP and CBZ | Basic comic input |
| P0 | JPEG, PNG, WebP, and natural sorting | Common comic formats and correct page order |
| P0 | Single pages and spreads, right-to-left and left-to-right reading, separate cover, separate or split landscape pages, and spread offset correction | Appropriate display for each comic |
| P0 | Next and previous pages, arbitrary page selection, first and last pages, and fullscreen | Reading controls |
| P0 | Automatic page advance (15-second interval) | Read pages without manual input |
| P0 | Fit to window, width, or height, actual size, zoom, and drag to pan | Reading at different image sizes |
| P0 | Previous and next books, folder and book lists | Continuous reading across comic volumes |
| P0 | History, saved reading position, explicit resume, per-book display settings, and application-wide defaults | Start reading with the appropriate state |
| P0 | Asynchronous decoding, prefetching, memory limits, and cancellation | Responsive consecutive page turns |
| P0 | RAR, CBR, 7z, and CB7 | Support everyday comic archives |
| P0 | PDF page display, zoom, spreads, and restoration of reading position | Read PDF comics with the same controls |
| P0 | Page list, thumbnails, and per-book bookmarks | Find the desired page or book |
| P0 | Record and display reading progress per book | See how many volumes have been read |
| P1 | Key settings, configurable automatic page interval, and history search | Expand controls and search |
| P2 | Image rotation, magnifier, and pointer-centered zoom | Expand reading controls as needed |
| P2 | Nested archives, video, playlists, image correction, scripts, docking, and theme editing | Add after establishing a need |

P0 features are required for the initial release. P1 features are candidates for the next additions. P2 features will be considered as needed.

The main purpose of PDF support is reading comics. Display each page with the same controls used for images and comic archives. Document-reader features such as text selection, text search, and annotations are outside the initial scope.

## Opening books

- Open image folders, comic archives, and PDFs as books.
- When an image file is opened directly, open its containing folder as a book and start at that image.
- Open books through file pickers, folder pickers, external drag and drop, and bookshelf selection.

## Navigation between books

- Move to the next or previous book. Books are sorted by file name in natural order.
- Indicate to the user when the current page is the last page of the book.
- Open the next book when the user advances beyond the last page.

## Bookshelf, history, and bookmarks

- Browse the bookshelf's folder tree to find and open local books.
- Select a thumbnail from the page list to jump to the desired page.
- Reopen previously opened books from history.
- Bookmark entire books. Individual page bookmarks are outside the initial scope.
- Record reading progress for each book and distinguish unread, reading, and completed books in the bookshelf and history. Record a book as completed when the reader reaches its last page.

## Saving reading state and settings

- Save display settings such as reading direction and single-page or spread mode for each book. Allow application-wide defaults and apply them to new books.
- Save the reading position for each book. Open books from the first page by default and offer an explicit action to resume from the saved position.
- Save the last opened book and window state. Allow users to choose independently whether each is restored on startup. Both restoration options are disabled by default.

## Minimum screen layout

- Place the image display area in the center with a solid background that can be light or dark to suit the display.
- Place the book list in a side panel that can be closed during reading.
- Allow users to check and change the page number and total count, page jump, reading direction, and display mode while reading.
- In fullscreen mode, maximize the content and show the control panels only when needed.
- Use the same book-opening process for file selection, folder selection, and external drops.

The initial interaction proposal assigns the left arrow to the next page and the right arrow to the previous page for right-to-left reading, reversing them for left-to-right reading. Home and End go to the first and last pages. F11 enters fullscreen, and Esc exits it. The mouse wheel normally turns pages, Ctrl+wheel zooms, and dragging pans when zoomed in. Buttons and keyboard shortcuts invoke the same commands.

Automatic page advance can be started and stopped. It moves to the next displayed page every 15 seconds, or to the next spread in spread mode. After displaying the last page for 15 seconds, it moves to the next book and stops if no next book exists. Customizing the interval and editing key bindings are outside the initial scope.
