# Panelope implementation plan

English | [日本語](implementation-plan.ja.md)

Based on the [requirements](requirements.md) and [architecture](architecture.md), define the order of implementation and acceptance testing.

## Initial technical validation

> Initial plan. For work completed during the subsequent GPUI PoC and additional validation, see the [technical validation list](README.md#technical-validation).

Before implementing the application, validate a small prototype with a folder and a CBZ containing the same images.

1. Display a single image and a spread in a GTK4 window.
2. Zoom, pan, and navigate images approximately 4000×6000 pixels in size.
3. Navigate a CBZ with approximately 200 pages without extracting the entire archive.
4. Keep the UI responsive during consecutive page turns and prevent stale images from appearing after switching to another book.
5. Keep image caches and the number of open files within specified limits.
6. Verify Wayland, X11 if required, file drops, and fullscreen operation on the target Ubuntu release.

These items had not yet been prototyped or measured at this stage. Also verify file selection and approximately 16 consecutive page turns. Determine the actual Ubuntu version, minimum supported GTK version, and image library dependency versions through prototyping.

## Implementation sequence and acceptance criteria

| Stage | Implementation | Acceptance criteria |
| --- | --- | --- |
| 1 | BookSource and natural sorting | A folder and CBZ containing the same images can be read with the same order and image content |
| 2 | ReaderController, image decoding, and single-page view | Open, next, previous, first, last, and page jump controls work |
| 3 | FramePlanner, left/right placement, covers, landscape pages, display mode changes, and spread correction | Matches the expected spread test results without skipping pages during forward or backward navigation |
| 4 | Fit, zoom, drag, and fullscreen | Image position remains easy to control after resizing the window or zooming |
| 5 | Prefetching, cancellation, and capacity control | No stale images are rendered during rapid page turns or after switching books |
| 6 | Bookshelf, page list, history, bookmarks, reading progress, and persistence | Move between volumes, start reading from the first page by default, explicitly resume reading, and restore settings |
| 7 | RAR, 7z, PdfSource, and PDF rendering | Open all supported file formats with the same reading controls |
| 8 | Automatic page advance | Advance at 15-second intervals and go from the last page to the next book |
| 9 | Test with real material | Test small books, books with hundreds of pages, corrupted images, and books containing different aspect ratios |

## Test plan

| Subject | Input and expected result |
| --- | --- |
| Natural order | p1.jpg, p10.jpg, and p2.jpg are ordered as p1, p2, p10 |
| Container equivalence | A folder and ZIP with the same images have identical page sequences and image content |
| Separate cover | Page 1 is displayed alone, followed by pages 2 and 3 as a spread |
| Separate landscape page | Portrait pages before and after a landscape image are not incorrectly paired with it |
| Odd page count | Display the single remaining page at the end |
| Left/right placement | Switching between RTL and LTR reverses only the left/right placement within a spread |
| Split display | Display one landscape image twice, each half in reading order |
| Mode change | Switching from spread to single-page mode keeps the image being read visible |
| Race condition | Open A and immediately open B. A delayed result from A does not appear in B |
| Error handling | Provide appropriate notifications for empty books, corrupted ZIPs, corrupted images, and deleted books |
| History | Normally open from the first page. When explicitly resuming, use the saved PageId even after sorting changes |
| Reading progress | Display books as completed when their last page is reached |
| Automatic page advance | Advance to the next frame at 15-second intervals. Advance from the last page to the next book and stop when no next book exists |
| Resources | Repeated book switches do not cause open streams or memory to grow indefinitely |
| PDF | Render comic PDFs in their internal page order and support spreads and zoom. Notify the user of corrupted or password-protected PDFs |
| UI responsiveness | Process window input while decoding large images |

During performance validation, distinguish cold-cache and warm-cache runs. Record time to initial display, time from page input to rendering, and peak memory. Also record the test book composition, image sizes, and hardware conditions.
