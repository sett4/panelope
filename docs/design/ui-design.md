# UI design guide

English | [日本語](ui-design.ja.md)

This guide is under discussion. Update it as decisions become the design criteria for the actual application.

The target is Panelope, a desktop comic reader for Ubuntu. See the [requirements](requirements.md) for the feature scope.

## Proposed design principles

- Center the experience on reading. Allocate the largest area of the window to displaying pages.
- Minimize the steps to find a book, read it, and move to the next book.
- Support mouse and keyboard controls for page turns, display mode, reading direction, and fullscreen.
- Allow frequently changed reading settings to be changed in place.
- Match UI density to the frequency of use. Allow users to close areas other than the page display and focus on reading.

## Layout proposals

Adopt A, the reader-centered single-screen layout, as the base layout. Dimensions, auxiliary panel details, and the behavior of display switches remain under discussion.

### A. Reader-centered single screen (adopted)

```text
┌─────────────────────────────────────────────┐
│ Shelf  Open      Book name   Display options│
├──────────┬──────────────────────────────────┤
│ Shelf    │                                  │
│          │          Current page            │
│ Books /  │                                  │
│ history  │                                  │
├──────────┴──────────────────────────────────┤
│ Page number      ──────●────────       Zoom │
└─────────────────────────────────────────────┘
```

Users can find the next book in the shelf while reading. Closing the shelf allocates its space to the page display. The shelf and page list share the left sidebar and can be switched using a vertical icon bar.

### B. Switch between the bookshelf and reader screens (alternative)

```text
┌─────────────────────┐    ┌─────────────────────┐
│ Shelf  History Open │    │ Back      Book name │
├─────────────────────┤    ├─────────────────────┤
│                     │    │                     │
│ Book list           │ →  │ Current page        │
│                     │    │                     │
│                     │    ├─────────────────────┤
│                     │    │ Page number / tools │
└─────────────────────┘    └─────────────────────┘
```

The entire screen is available for finding books, which suits users who prioritize browsing their collection. Opening another book while reading requires switching screens.

### C. Reader with multiple auxiliary panels (alternative)

```text
┌─────────────────────────────────────────────┐
│ Shelf  Open      Book name   Display options│
├────────┬─────────────────────────┬──────────┤
│        │                         │          │
│ Shelf  │       Current page      │ Page list│
│        │                         │          │
├────────┴─────────────────────────┴──────────┤
│ Page number      ──────●────────       Zoom │
└─────────────────────────────────────────────┘
```

Users can refer to the books and page lists simultaneously. This is convenient on a large screen, but on narrow windows it reduces the reading area.

## Sidebar (adopted)

Place a vertical icon bar on the left edge, with the selected side panel to its right. The goal is to make switching tasks intuitive for users familiar with VS Code.

```text
┌──────────────────────────────────────┐
│ Toolbar                              │
├───┬─────────────┬────────────────────┤
│ □ │ Shelf       │                    │
│ ▤ │             │                    │
│ ◷ │ Book list   │     Page display   │
│ ☆ │             │                    │
│   │             │                    │
├───┴─────────────┴────────────────────┤
│ Page controls and progress           │
└──────────────────────────────────────┘
```

| Panel | Purpose | Requirements priority |
| --- | --- | --- |
| Bookshelf | Find folders and books | P0 |
| Pages | Find pages in the current book | P0 |
| History | Open previously read books and resume reading | P0 |
| Bookmarks | Find bookmarked books | P0 |

Show one panel at a time and switch panels by selecting an icon. Because the panels share the same area, adding panels does not change the width available for reading. The sidebar is collapsible.

Users can drag the boundary between the sidebar and page display to change the panel width. Retain the previous width when closing the panel and restore it when the panel reopens. Recalculate the page display size based on the remaining area.

The sidebar starts at 240 px. Drag the divider to shrink it to 160 px or expand it until the reader has 160 px left. The icon bar occupies 48 px and the divider occupies 5 px.

## Bookshelf (file tree adopted)

The bookshelf displays a local folder hierarchy as a file tree. Users can expand and collapse folders to locate image folders, comic archives, and PDFs. The tree should identify the current book.

Browsing by file name and hierarchy is the basis of the bookshelf. The initial release lets users choose a single arbitrary folder as the bookshelf root and switch to another folder. Multiple roots and workspaces are outside the scope of the initial release.

Treat the root folder as the starting point of the tree to prepare for adding multiple roots later. Avoid using positions relative to the root as book identifiers or in reading history. This reduces the implementation cost of adding multiple roots later.

Opening a folder itself as a book and the location of sorting and search controls remain under discussion.

## Top and bottom control bars (adopted)

The top toolbar handles book and display format operations. The bottom control bar handles page navigation, reading progress, and zoom.

```text
┌────────────────────────────────────────────────────┐
│ Open              Book name   Display    Fullscreen│
├────────────────────────────────────────────────────┤
│                                                    │
│                    Page display                    │
│                                                    │
├────────────────────────────────────────────────────┤
│ Prev / Next  12/180  ━━━━●━━━━━━    −  100%  +     │
└────────────────────────────────────────────────────┘
```

| Area | Role | Example operations |
| --- | --- | --- |
| Top | Book and display format | Open, book name, single page or spread, reading direction, fullscreen |
| Bottom | Page navigation, reading progress, zoom | Previous/next page, page number, slider, auto advance, change zoom |

Click or drag the bottom slider to seek. The first page is at the right end for right-to-left reading and at the left end for left-to-right reading. Select a thumbnail in the Pages panel to jump to that page.

## Window and display states (adopted)

Support moving, resizing, maximizing, and restoring the window to its original size as in a normal desktop application. Recalculate the page display area based on window size and apply the selected fit setting.

| Display state | Vertical icon bar | Sidebar | Top and bottom control bars |
| --- | --- | --- | --- |
| Normal | Visible | Visible | Always visible |
| Sidebar collapsed | Visible | Hidden | Always visible |
| Fullscreen | Hidden | Hidden | Shown when needed |

Apply automatic hiding of control bars in fullscreen mode. In a normal window, keep both bars visible after resizing. Upon exiting fullscreen, restore the previous dimensions of the normal window and whether the sidebar was visible.

The minimum window size is 560 × 380 logical pixels. Narrowing the window keeps the sidebar open. The top bar truncates long book titles. The bottom slider resizes between the page controls and the playback and zoom controls.

[GPUI technical validation](../../poc/gpui-reader/validation/display/README.md) confirmed that reducing the window dimensions preserved page display in X11. It also confirmed switching to and returning from fullscreen on X11 and GNOME Wayland.

## Visual design (adopted)

Adopt a compact desktop utility design. Use VS Code as a reference for information density and usability while tailoring the design to the operations and display content required by a comic reader.

- Keep toolbars and icons compact to maximize space for the page display.
- Use predominantly neutral UI colors. An accent color should identify the selected panel, focused element, and current page.
- Design for both light and dark themes.
- Use a solid background in the page display area to avoid distracting the reader.
- Typography, icon selection, base dimensions, and specific theme colors remain under discussion.

## Settings screen (adopted)

The settings screen changes application-wide behavior and defaults for new books. Place controls that users frequently change while reading in the reader's toolbars.

### Screen structure

Place a gear icon at the bottom of the vertical icon bar to open settings. Switch the reader area to a dedicated in-app screen. Closing settings restores the book, page position, and sidebar visibility from before settings were opened.

```text
┌──────────────────────────────────────────────────┐
│ Settings                                  [Close]│
├───┬──────────────┬───────────────────────────────┤
│ □ │ Categories   │ Appearance                    │
│ ▤ │              │                               │
│ ◷ │  General     │ Theme                 [Dark ▾]│
│ ☆ │  Appearance  │ Page background [Choose color]│
│   │  Reading     │                               │
│   │  Shortcuts   │ Setting description           │
│   │              │                               │
│ ⚙ │              │                               │
└───┴──────────────┴───────────────────────────────┘
```

Display categories on the left and the selected settings on the right. Allow independent scrolling of the category list and settings content. The settings content contains a page heading, setting names, short descriptions, and controls for selecting values. Use a structure that allows adding a search field if the growing number of settings makes them hard to find.

### Candidate settings

The following candidates are based on the current requirements. Decide adoption timing, defaults, and options for each setting during implementation.

| Category | Candidate settings |
| --- | --- |
| General | Independently restore the previous book and window state on startup |
| Appearance | Light and dark themes, background color of the page display area |
| Reading | Default reading direction, single page or spread, fit, and handling of cover and landscape pages for new books |
| Shortcuts | Configure keyboard shortcuts for commands (P1) |

Start by showing categories that contain implemented settings. If the number of settings grows, consider adding categories such as bookshelf, history, and advanced settings.

### Changes and persistence

- Use controls appropriate for each setting value, such as checkboxes, selection lists, and numeric inputs.
- Apply and save valid values when they change. Validate free-form input such as numbers when confirmed, and show the reason next to the setting if the value is invalid.
- Provide a way to restore defaults for each setting individually.
- Changes to reading direction and display mode in the reader apply to the current book. The defaults in the settings screen apply to newly opened books. Restore saved per-book settings when reading a book again.
- Persist application-wide settings and per-book reading state according to [History and settings in the architecture](architecture.md#history-and-settings).

Use GPUI's existing root layout to compose the icon bar and category list on the left and settings content on the right. GPUI Kit's buttons and selection controls are candidates. Implementing the settings screen, opening it with a shortcut, adding search, and adjusting the theme remain future topics.

## Wireframes (based on GPUI)

The layouts assume a screen measuring 1120 × 720 logical pixels. The gray area represents comic images. Colors, dimensions, and label details will be adjusted during prototyping.

### Normal view

![Normal view with the bookshelf and a right-to-left spread](wireframes/normal.png)

Place the window title area and toolbar at the top. The center, from left to right, contains the icon bar, bookshelf, draggable boundary, and reader. Place page navigation and zoom at the bottom. In the figure, the reading direction is right to left, with page 12 on the right and page 13 on the left. The proposed slider also progresses from right to left.

### Sidebar collapsed

![Normal view with the sidebar collapsed](wireframes/collapsed.png)

Keep the icon bar and control bars visible while allocating the bookshelf area to the reader. Reopening the bookshelf restores its last width.

### Fullscreen view

![Fullscreen reading view](wireframes/fullscreen.png)

![Fullscreen with control bars visible](wireframes/fullscreen-controls.png)

Hide the title area, icon bar, and sidebar. When showing control bars, reserve space at the top and bottom and fit the page within the remaining area. This keeps the control bars from obscuring parts of the page.

Move the pointer less than 46 logical pixels from either the top or bottom edge to show both bars. While the second row of display options is visible, the top region extends to 86 px. Leaving both regions hides the bars unless the autoplay menu is open.

### GPUI layout structure

Build on `Render`, the flex layout of `div()`, and GPUI Kit's Tree, validated in the existing [GPUI PoC](../../poc/gpui-reader/README.md). The diagram shows how the proposed elements are laid out. The names are descriptive and do not specify final Rust types or modules.

```text
Window
└─ Reader root (flex_col, size_full)
   ├─ Top toolbar (flex_none)
   ├─ Content row (flex_row, flex_1, min_h(0))
   │  ├─ Activity bar (flex_none, fixed width)
   │  ├─ Active side panel (flex_none, saved width)
   │  │  ├─ Panel header (flex_none)
   │  │  └─ Panel content (flex_1, scroll or virtualized)
   │  ├─ Resize handle (flex_none)
   │  └─ Reader viewport (flex_1, min_w(0), overflow_hidden)
   └─ Bottom toolbar (flex_none)
```

| Area | Proposed initial logical px | GPUI structure |
| --- | --- | --- |
| Top and bottom control bars | Height 40 | Fixed-height rows, buttons and menus |
| Vertical icon bar | Width 48 | Fixed-width column, switch between tasks |
| Sidebar | Initial width 240 | Store width as state. Content fits the remaining height |
| Resize handle | Width 4 | Update the width with GPUI mouse events |
| Page display | Remaining width and height | Fit and render within the allocated area |

The title area follows window decorations. While fullscreen controls are hidden, expand the reader to fill the root. When control bars are visible, allocate the remaining area to the reader after subtracting their height. When panels open or close, the window changes size, or HiDPI scale changes, place pages within the actual reader drawing area allocated by GPUI.

GPUI Kit's Tree is a candidate for the bookshelf, and the existing PoC's virtualized grid is a candidate for page thumbnails. Switch between history and bookmarks in the same sidebar using the vertical icon bar.

## Interactive GPUI prototype

See the [launch instructions and validation on actual screens](../../poc/gpui-reader/validation/ui-prototype/README.md). The dark-themed UI based on the wireframes was made interactive in the existing GPUI PoC. The top control bar is icon-focused, with a tooltip for each icon.

![Spread view in the GPUI prototype](../../poc/gpui-reader/validation/ui-prototype/spread.png)

## Topics for discussion

| Topic | Questions |
| --- | --- |
| Bookshelf | How to open books, sorting, and search |
| Page navigation | Where to offer direct page number entry |
| Reading settings | Individual items in control bars, menus, and settings, and detailed specifications for the settings screen |
| Visual design details | Specific colors, spacing, typography, icons, and selection states |

## Narrow window and fullscreen regression check

1. Open a four-page book in single-page, right-to-left mode. Resize the window to 560 × 380. Open Pages and use the bottom left arrow to reach page 2.
2. Drag Pages to its maximum width and close it. Click the left end of the slider to reach page 4. Reopen Pages and check that it retains its width.
3. Open Display options and press F11. Move the pointer to the top edge and then to the middle of the second row. Click Single cover and check that its check mark toggles.
4. Move to the center of the reader and then to 60 px below the top edge. The bars should stay hidden. Reveal them at the bottom edge. Press Esc and check that the previous window size and Pages panel return.
