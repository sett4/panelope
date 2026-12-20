# Folder tree and bookshelf validation

English | [日本語](README.ja.md)

## Objective

Confirm that GPUI 0.3.0 can browse a hierarchical filesystem while displaying the current page and bookshelf together.

![PDF opened from the bookshelf](pdf.png)

## Technologies used

- Rust 1.100.0, GPUI 0.3.0, and GPUI Kit 1.0.0.
- GPUI Kit TreeState, Tree, and ListItem. The `uniform_list` within gpui-base renders visible rows.
- Filesystem scans run on the GPUI `background_executor`.
- The viewer uses the existing Book and page cache to read images, ZIP, CBZ, and PDF files.

This combination built successfully without changing the existing GPUI version.

## Implementation and controls

| Control | Behavior |
| --- | --- |
| Click a folder | Expand or collapse |
| Click a CBZ, ZIP, or PDF | Open the book |
| Select an image folder and click Open, or double-click | Open the folder as a book |
| Root… / Up | Change bookshelf root / move to parent |
| Shelf | Show or hide bookshelf |

The first expansion of a folder scans only its immediate children. Folders appear first, in natural order. Images appear as an image folder that can be opened as a book, rather than as individual rows. Hidden entries and symbolic links are excluded from scanning. A green mark on the tree identifies the currently open book.

Changing the bookshelf root updates its generation number and discards results from the previous root. Hiding the bookshelf expands the reading area to the full window width.

## Results

Mouse clicks and wheel operations were tested on an isolated Xvfb instance (1280×900, software Vulkan).

| Item | Result |
| --- | --- |
| Lazy scan at startup | Scanned only 3 items at the root |
| Folder expansion | Added 3 immediate children of the expanded folder |
| CBZ and PDF | Confirmed each first page and current book highlight |
| Image folder | Opened a 4-page image book with Open and displayed the first page |
| Folder containing 2,500 CBZ files | Expanded, displayed from Volume 1 in natural order, scrolled near Volume 79 with the wheel, and opened Volume 81 |
| Navigate to parent directory | Set the parent as the root with Up, preserving the open Volume 81 |
| Hide bookshelf | Preserved the displayed image and repositioned it in the center |

The [validation log](x11.log) records directory scanning and page rendering. On physical hardware with Wayland and AMD Radeon RX 6600 XT, launching with a PDF argument also confirmed that the parent folder was scanned and the first page rendered ([hardware log](wayland.log)).

![Tree expanded to 2,500 entries](large.png)

![After scrolling](scrolled.png)

[Opened image folder](images.png) · [Hidden bookshelf](hidden.png) · [Book selected after scrolling](scrolled-open.png) · [Navigation to parent folder](up.png)

## Reproduction

Run from the repository root.

```bash
mise exec -- cargo run --locked --release --manifest-path poc/gpui-reader/Cargo.toml -- /path/to/library
```

Prepare a folder with real comics, CBZ files, and PDFs. Expand the tree and open each kind. Set `PANELOPE_TRACE=1` on launch to inspect lazy scanning in the logs. See the [PoC README](../../README.md) for PDF preparation.

## Decision for the production implementation

GPUI Kit provides hierarchical display in a virtual list, expansion and collapse, selection, and scrolling. The application can own the filesystem model and coordinate the tree's display state with page navigation.

Large network mounts and response times with tens of thousands of entries, filesystem change monitoring, persistence of roots and expansion state, comprehensive keyboard and accessibility tests, and adjustable sidebar width remain implementation topics.
