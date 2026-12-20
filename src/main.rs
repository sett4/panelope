mod archive;
mod book;
mod bookshelf;
mod cache;
mod catalog;
mod frame;
mod i18n;
mod pdf;
mod store;
mod thumbnails;
mod ui;
rust_i18n::i18n!("locales", fallback = "en");

use book::Book;
use bookshelf::Bookshelf;
use cache::{LoadedPage, PageCache, PageKey};
use gpui::{
    App, Bounds, Context, ExternalPaths, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, PathPromptOptions, Pixels, Point, ScrollDelta, ScrollEvent, Subscription,
    Window, WindowBounds, WindowOptions, div, point, prelude::*, px, rgb, size,
};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

const GAP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Single,
    Spread,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpenMode {
    Start,
    Resume,
    RestoreSession,
}

#[derive(Clone, Copy)]
enum ReaderError {
    Picker,
    Open,
    Adjacent,
    Decode,
    Cache,
}

impl ReaderError {
    fn message(self) -> String {
        match self {
            Self::Picker => rust_i18n::t!("error.picker").to_string(),
            Self::Open => rust_i18n::t!("error.open").to_string(),
            Self::Adjacent => rust_i18n::t!("error.adjacent").to_string(),
            Self::Decode => rust_i18n::t!("error.decode").to_string(),
            Self::Cache => rust_i18n::t!("error.cache").to_string(),
        }
    }
}

struct Reader {
    focus: FocusHandle,
    book: Option<Arc<Book>>,
    bookshelf: Bookshelf,
    shelf_visible: bool,
    ui: ui::ReaderUi,
    thumbnails: thumbnails::Thumbnails,
    _tree_subscription: Subscription,
    cursor: usize,
    frame_cursor: usize,
    frames: Vec<Vec<frame::Position>>,
    layout: frame::Layout,
    spread_offsets: Vec<usize>,
    mode: Mode,
    rtl: bool,
    zoom: f32,
    fit_mode: store::Fit,
    pan: Point<Pixels>,
    last_mouse: Option<Point<Pixels>>,
    request: u64,
    book_epoch: u64,
    decoding: bool,
    cache: PageCache,
    attempted: HashSet<PageKey>,
    render_edge: Option<u32>,
    forward: bool,
    prefetch: bool,
    trace: bool,
    request_started: Instant,
    trace_frame: bool,
    last_frame: u64,
    opening: bool,
    open_cancel: Arc<AtomicBool>,
    auto_epoch: u64,
    autoplay: bool,
    adjacent_pending: bool,
    pages: Vec<LoadedPage>,
    error: Option<ReaderError>,
}

impl Reader {
    fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        path: Option<PathBuf>,
        store: store::Store,
    ) -> Self {
        window.set_window_title("Panelope");
        let trace = std::env::var_os("PANELOPE_TRACE").is_some();
        if trace {
            if let Some(gpu) = window.gpu_specs() {
                eprintln!(
                    "gpu device={} software={} driver={}",
                    gpu.device_name, gpu.is_software_emulated, gpu.driver_name
                );
            }
        }
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let bookshelf = Bookshelf::new(cx);
        let tree_subscription =
            cx.subscribe_in(&bookshelf.tree, window, |reader, _, event, window, cx| {
                reader.tree_event(event, window, cx)
            });
        let mut reader = Self {
            focus,
            book: None,
            bookshelf,
            shelf_visible: true,
            ui: ui::ReaderUi::new(store),
            thumbnails: thumbnails::Thumbnails::default(),
            _tree_subscription: tree_subscription,
            cursor: 0,
            frame_cursor: 0,
            frames: Vec::new(),
            layout: frame::Layout::default(),
            spread_offsets: Vec::new(),
            mode: Mode::Single,
            rtl: true,
            zoom: 1.0,
            fit_mode: store::Fit::Whole,
            pan: point(px(0.), px(0.)),
            last_mouse: None,
            request: 0,
            book_epoch: 0,
            decoding: false,
            cache: PageCache::default(),
            attempted: HashSet::new(),
            render_edge: None,
            forward: true,
            prefetch: std::env::var("PANELOPE_PREFETCH").as_deref() != Ok("0"),
            trace,
            request_started: Instant::now(),
            trace_frame: false,
            last_frame: 0,
            opening: false,
            open_cancel: Arc::new(AtomicBool::new(false)),
            auto_epoch: 0,
            autoplay: false,
            adjacent_pending: false,
            pages: Vec::new(),
            error: None,
        };
        if let Some(path) = path {
            let path = bookshelf::absolute(&path);
            if path.is_dir() {
                reader.set_library_root(path, true, window, cx);
            } else {
                let root = path.parent().unwrap_or(&path).to_owned();
                reader.set_library_root(root, false, window, cx);
                reader.open(path, window, cx);
            }
        } else {
            reader.restore_library_root(window, cx);
            if reader.ui.store.settings.restore_book {
                if let Some(path) = reader.ui.store.session.last_book.clone() {
                    reader.open_at(path, OpenMode::RestoreSession, window, cx);
                }
            }
        }
        reader
    }

    fn choose(&mut self, directories: bool, window: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: !directories,
            directories,
            multiple: false,
            prompt: Some(rust_i18n::t!("reader.open_book").to_string().into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = picker.await;
            let _ = this.update_in(cx, |this, window, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        this.open(path, window, cx);
                    }
                }
                Ok(Ok(None)) => (),
                Ok(Err(error)) => {
                    eprintln!("File picker failed: {error:#}");
                    this.error = Some(ReaderError::Picker);
                    cx.notify();
                }
                Err(error) => {
                    eprintln!("File picker failed: {error:#}");
                    this.error = Some(ReaderError::Picker);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.open_at(path, OpenMode::Start, window, cx);
    }

    fn open_at(
        &mut self,
        path: PathBuf,
        mode: OpenMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.request += 1;
        self.book_epoch += 1;
        self.adjacent_pending = false;
        self.open_cancel.store(true, Ordering::Relaxed);
        self.open_cancel = Arc::new(AtomicBool::new(false));
        let canceled = self.open_cancel.clone();
        let request = self.request;
        self.book = None;
        self.render_edge = None;
        self.forward = true;
        self.opening = true;
        self.error = None;
        self.pages.clear();
        self.frames.clear();
        self.cache.clear(window);
        self.thumbnails.reset(window);
        self.attempted.clear();
        self.trace_frame = false;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { Book::open(&path, &canceled) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.request != request {
                    return;
                }
                this.opening = false;
                match result {
                    Ok((book, start)) => {
                        let path = book.path.clone();
                        let mut start = start;
                        let defaults = this.ui.store.settings.defaults;
                        this.rtl = defaults.rtl;
                        this.mode = if defaults.spread {
                            Mode::Spread
                        } else {
                            Mode::Single
                        };
                        this.layout = defaults.layout;
                        this.spread_offsets.clear();
                        this.fit_mode = defaults.fit;
                        let mut part = frame::Part::Whole;
                        if let Some(record) = this.ui.store.library.records.get(&path) {
                            this.rtl = record.rtl;
                            this.layout = record.layout;
                            this.spread_offsets = record.spread_offsets.clone();
                            this.spread_offsets.sort_unstable();
                            this.spread_offsets.dedup();
                            this.fit_mode = record.fit;
                            this.mode = if record.spread {
                                Mode::Spread
                            } else {
                                Mode::Single
                            };
                            if mode != OpenMode::Start {
                                part = record.part;
                                start = book.locate(&record.page, record.occurrence, record.index);
                            }
                        }
                        this.book = Some(Arc::new(book));
                        this.ui.record(path.clone());
                        this.reveal_book(path, mode != OpenMode::RestoreSession, window, cx);
                        this.rebuild_frames(start);
                        if mode != OpenMode::Start {
                            if let Some(index) = this
                                .frames
                                .iter()
                                .position(|f| f.iter().any(|p| p.page == start && p.part == part))
                            {
                                this.select_frame(index);
                            }
                        }
                        this.request_frame(window, cx);
                    }
                    Err(error) => {
                        eprintln!("Open failed: {error:#}");
                        this.error = Some(ReaderError::Open);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save_reading(&mut self) {
        if let Some(book) = &self.book {
            let completed = self.frame_cursor + 1 == self.frames.len();
            let record = self
                .ui
                .store
                .library
                .records
                .entry(book.path.clone())
                .or_default();
            record.page = book.name(self.cursor).to_owned();
            record.index = self.cursor;
            record.occurrence = book.occurrence(self.cursor);
            record.rtl = self.rtl;
            record.spread = self.mode == Mode::Spread;
            record.completed |= completed;
            record.part = self.frames[self.frame_cursor][0].part;
            record.layout = self.layout;
            record.spread_offsets.clone_from(&self.spread_offsets);
            record.fit = self.fit_mode;
        }
        if let Err(err) = self.ui.store.save_library() {
            eprintln!("Cannot save reading history: {err:#}");
        }
    }

    fn rebuild_frames(&mut self, page: usize) {
        let Some(book) = &self.book else { return };
        let landscape: Vec<_> = (0..book.len()).map(|i| book.landscape(i)).collect();
        self.frames = frame::plan(
            &landscape,
            self.mode == Mode::Spread,
            self.rtl,
            self.layout,
            &self.spread_offsets,
        );
        self.select_page(page);
    }

    fn select_page(&mut self, page: usize) {
        let index = self
            .frames
            .iter()
            .position(|f| f.iter().any(|p| p.page == page))
            .unwrap_or(0);
        self.select_frame(index);
    }

    fn select_frame(&mut self, index: usize) {
        self.frame_cursor = index;
        self.cursor = self.frames[index][0].page;
    }

    fn frame_start(&self, page: usize) -> usize {
        self.frames
            .iter()
            .find(|f| f.iter().any(|p| p.page == page))
            .map(|f| f[0].page)
            .unwrap_or(page)
    }

    fn frame_count(&self) -> usize {
        self.frames.get(self.frame_cursor).map_or(0, Vec::len)
    }

    fn navigate(
        &mut self,
        forward: bool,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.book.is_none() {
            return;
        }
        if shift && self.mode == Mode::Spread {
            self.shift_page(forward, window, cx);
            return;
        }
        let next = if forward {
            self.frame_cursor.checked_add(1)
        } else {
            self.frame_cursor.checked_sub(1)
        };
        match next {
            Some(next) if next < self.frames.len() => {
                self.forward = forward;
                self.select_frame(next);
                self.request_frame(window, cx);
            }
            _ if forward => self.move_book(true, window, cx),
            _ => (),
        }
    }

    fn shift_page(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((index, position)) = frame::shift_target(&self.frames, self.frame_cursor, forward)
        else {
            return;
        };
        self.forward = forward;
        if self.frames[index][0] == position && !self.spread_offsets.contains(&position.page) {
            self.select_frame(index);
        } else {
            let book = self.book.as_ref().unwrap();
            let landscape: Vec<_> = (0..book.len()).map(|i| book.landscape(i)).collect();
            frame::flip_run(
                &landscape,
                self.layout,
                &mut self.spread_offsets,
                position.page,
            );
            self.rebuild_frames(position.page);
        }
        self.request_frame(window, cx);
    }

    fn move_book(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        if self.adjacent_pending {
            return;
        }
        let path = book.path.clone();
        let epoch = self.book_epoch;
        let position = (self.frame_cursor, self.cursor);
        self.adjacent_pending = true;
        let task = cx
            .background_executor()
            .spawn(async move { catalog::adjacent(&path, forward) });
        cx.spawn_in(window, async move |this, cx| {
            let next = task.await;
            let _ = this.update_in(cx, |reader, window, cx| {
                if reader.book_epoch != epoch {
                    return;
                }
                reader.adjacent_pending = false;
                if (reader.frame_cursor, reader.cursor) != position {
                    return;
                }
                match next {
                    Ok(Some(path)) => reader.open(path, window, cx),
                    Ok(None) if forward && reader.autoplay => {
                        reader.autoplay = false;
                        reader.auto_epoch += 1;
                    }
                    Ok(None) => (),
                    Err(error) => {
                        eprintln!("Adjacent book failed: {error:#}");
                        reader.error = Some(ReaderError::Adjacent);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_autoplay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.book.is_none() && !self.autoplay {
            return;
        }
        self.autoplay = !self.autoplay;
        self.restart_autoplay(window, cx);
    }

    fn restart_autoplay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.auto_epoch += 1;
        cx.notify();
        if !self.autoplay {
            return;
        }
        let epoch = self.auto_epoch;
        let interval = self.ui.store.settings.autoplay_interval();
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                executor
                    .timer(std::time::Duration::from_secs(interval))
                    .await;
                let result = this.update_in(cx, |reader, window, cx| {
                    if !reader.autoplay || reader.auto_epoch != epoch {
                        return false;
                    }
                    if reader.error.is_some() {
                        reader.autoplay = false;
                        cx.notify();
                        return false;
                    }
                    if !reader.opening && reader.book.is_some() && !reader.pages.is_empty() {
                        reader.navigate(true, false, window, cx);
                    }
                    true
                });
                if !matches!(result, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn jump(&mut self, last: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.book.is_none() {
            return;
        }
        let next = if last { self.frames.len() - 1 } else { 0 };
        self.forward = next > self.frame_cursor;
        self.select_frame(next);
        self.request_frame(window, cx);
    }

    fn toggle_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = if self.mode == Mode::Single {
            Mode::Spread
        } else {
            Mode::Single
        };
        self.update_layout(window, cx);
    }

    fn update_layout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.book.is_some() {
            self.rebuild_frames(self.cursor);
            self.request_frame(window, cx);
        } else {
            cx.notify();
        }
    }

    fn frame_keys(&self, index: usize) -> Vec<PageKey> {
        self.frames
            .get(index)
            .into_iter()
            .flatten()
            .map(|p| PageKey {
                index: p.page,
                part: p.part,
                edge: self.render_edge,
            })
            .collect()
    }

    fn priority_pages(&self) -> Vec<PageKey> {
        let mut pages = self.current_keys();
        if self.prefetch {
            let current = self.frame_cursor;
            let forward = [
                current.checked_add(1),
                current.checked_sub(1),
                current.checked_add(2),
            ];
            let backward = [
                current.checked_sub(1),
                current.checked_add(1),
                current.checked_sub(2),
            ];
            for frame in if self.forward { forward } else { backward }
                .into_iter()
                .flatten()
            {
                pages.extend(self.frame_keys(frame));
            }
        }
        pages
    }

    fn current_keys(&self) -> Vec<PageKey> {
        self.frame_keys(self.frame_cursor)
    }

    fn target_render_edge(&self, window: &Window) -> Option<u32> {
        if self.book.is_none() {
            return None;
        }
        let (width, height) = self.ui_viewport(window);
        let edge = if let Some(book) = &self.book {
            if self.fit_mode == store::Fit::Original {
                self.current_keys()
                    .iter()
                    .filter_map(|key| book.dimensions(key.index))
                    .map(|(w, h)| w.max(h))
                    .max()
                    .unwrap_or(book::MAX_TEXTURE_EDGE) as f32
                    * self.zoom
            } else {
                width.max(height) * window.scale_factor() * self.zoom
            }
        } else {
            width.max(height)
        };
        Some(((edge / 512.).ceil() as u32 * 512).clamp(512, book::MAX_TEXTURE_EDGE))
    }

    fn request_resolution_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.target_render_edge(window) != self.render_edge {
            self.request_pages(window, cx, true);
        }
    }

    fn request_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_reading();
        self.thumbnails.reveal(self.cursor);
        self.request_pages(window, cx, false);
    }

    fn request_pages(&mut self, window: &mut Window, cx: &mut Context<Self>, keep_visible: bool) {
        self.render_edge = self.target_render_edge(window);
        self.request += 1;
        self.request_started = Instant::now();
        self.trace_frame = false;
        self.error = None;
        if !keep_visible {
            self.pan = point(px(0.), px(0.));
            self.pages.clear();
        }
        self.attempted.clear();
        let current = self.current_keys();
        let hit = current.iter().all(|&index| self.cache.contains(index));
        if self.trace {
            eprintln!(
                "request id={} first={} count={} hit={} bytes={} edge={}",
                self.request,
                self.cursor + 1,
                current.len(),
                hit,
                self.cache.bytes(),
                self.render_edge.unwrap_or(0)
            );
        }
        self.refresh_visible();
        self.start_decode(window, cx);
        cx.notify();
    }

    fn refresh_visible(&mut self) {
        if self.error.is_some() || self.book.is_none() {
            return;
        }
        let current = self.current_keys();
        if self
            .pages
            .iter()
            .map(|page| page.key)
            .eq(current.iter().copied())
        {
            return;
        }
        if !current.iter().all(|&index| self.cache.contains(index)) {
            return;
        }
        self.pages = current
            .into_iter()
            .filter_map(|index| self.cache.get(index))
            .collect();
        if !self.pages.is_empty() {
            eprintln!(
                "Displayed pages: {:?}",
                self.pages
                    .iter()
                    .map(|p| p.key.index + 1)
                    .collect::<Vec<_>>()
            );
            if self.trace {
                eprintln!(
                    "ready id={} first={} elapsed_us={} bytes={} entries={} evictions={} edge={}",
                    self.request,
                    self.cursor + 1,
                    self.request_started.elapsed().as_micros(),
                    self.cache.bytes(),
                    self.cache.len(),
                    self.cache.evictions(),
                    self.render_edge.unwrap_or(0)
                );
                self.trace_frame = true;
            }
        }
    }

    fn start_decode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.decoding || self.error.is_some() {
            return;
        }
        let Some(book) = self.book.clone() else {
            return;
        };
        let Some(index) = self
            .priority_pages()
            .into_iter()
            .find(|index| !self.cache.contains(*index) && !self.attempted.contains(index))
        else {
            self.start_thumbnail_decode(window, cx);
            return;
        };
        let epoch = self.book_epoch;
        self.attempted.insert(index);
        self.decoding = true;

        let task = cx.background_executor().spawn(async move {
            let started = Instant::now();
            (LoadedPage::decode(&book, index), started.elapsed())
        });
        cx.spawn_in(window, async move |this, cx| {
            let (result, duration) = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.decoding = false;
                // Only the active book owns this cache. A result from an older
                // navigation request within that book is useful if still desired.
                if this.book_epoch == epoch {
                    let priority = this.priority_pages();
                    if let Some(rank) = priority.iter().position(|&candidate| candidate == index) {
                        this.attempted.insert(index);
                        match result {
                            Ok(page) => {
                                let protected = rank.max(this.frame_count());
                                let mut protected_keys = priority[..protected].to_vec();
                                protected_keys.extend(this.pages.iter().map(|page| page.key));
                                let dimensions = (page.width, page.height);
                                let inserted = this.cache.insert(page, &protected_keys, window);
                                if !inserted && rank < this.frame_count() {
                                    this.error = Some(ReaderError::Cache);
                                }
                                if this.trace {
                                    eprintln!("decode page={} elapsed_us={} inserted={} bytes={} entries={} evictions={} edge={} width={} height={}", index.index+1, duration.as_micros(), inserted, this.cache.bytes(), this.cache.len(), this.cache.evictions(), index.edge.unwrap_or(0), dimensions.0, dimensions.1);
                                }
                            }
                            Err(error) => {
                                if rank < this.frame_count() {
                                    eprintln!("Page decode failed: {error:#}");
                                    this.error = Some(ReaderError::Decode);
                                }
                                if this.trace {
                                    eprintln!("decode_error page={} error={error:#}", index.index+1);
                                }
                            }
                        }
                    } else if this.trace {
                        eprintln!("discard page={} reason=obsolete", index.index+1);
                    }
                } else if this.trace {
                    eprintln!("discard page={} reason=book_changed", index.index+1);
                }
                this.refresh_visible();
                this.start_decode(window, cx);
                cx.notify();
            });
        }).detach();
    }

    fn change_zoom(&mut self, factor: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.zoom = (self.zoom * factor).clamp(0.25, 5.0);
        if self.zoom <= 1.0 {
            self.pan = point(px(0.), px(0.));
        }
        self.request_resolution_update(window, cx);
        cx.notify();
    }

    fn change_fit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fit_mode = self.fit_mode.next();
        self.fit(window, cx);
        self.save_reading();
    }

    fn fit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.zoom = 1.0;
        self.pan = point(px(0.), px(0.));
        self.request_resolution_update(window, cx);
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.tree_focused(window, cx)
            && matches!(
                event.keystroke.key.as_str(),
                "left" | "right" | "up" | "down" | "home" | "end" | "pageup" | "pagedown" | "space"
            )
        {
            return;
        }
        match event.keystroke.key.as_str() {
            "left" => self.navigate(self.rtl, event.keystroke.modifiers.shift, window, cx),
            "right" => self.navigate(!self.rtl, event.keystroke.modifiers.shift, window, cx),
            "space" | "pagedown" => {
                self.navigate(true, event.keystroke.modifiers.shift, window, cx)
            }
            "pageup" => self.navigate(false, event.keystroke.modifiers.shift, window, cx),
            "a" => self.toggle_autoplay(window, cx),
            "v" => self.toggle_mode(window, cx),
            "home" => self.jump(false, window, cx),
            "end" => self.jump(true, window, cx),
            "f11" => {
                self.ui.hide_overlay();
                window.toggle_fullscreen();
            }
            "escape" if self.ui.close_autoplay_menu() => cx.notify(),
            "escape" if window.is_fullscreen() => {
                self.ui.hide_overlay();
                window.toggle_fullscreen();
            }
            "1" => self.fit(window, cx),
            "+" | "=" => self.change_zoom(1.25, window, cx),
            "-" => self.change_zoom(0.8, window, cx),
            _ => (),
        }
    }

    fn scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = match event.delta {
            ScrollDelta::Pixels(point) => point.y.as_f32(),
            ScrollDelta::Lines(point) => point.y,
        };
        if delta.abs() < 0.1 {
            return;
        }
        if event.modifiers.control {
            self.change_zoom(if delta > 0. { 1.1 } else { 1. / 1.1 }, window, cx);
        } else {
            self.navigate(delta < 0., event.modifiers.shift, window, cx);
        }
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.last_mouse = Some(event.position);
    }

    fn mouse_move(&mut self, event: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.last_mouse = None;
            return;
        }
        if let Some(last) = self.last_mouse.replace(event.position) {
            if self.zoom > 1.0 || self.fit_mode != store::Fit::Whole {
                self.pan += event.position - last;
                cx.notify();
            }
        }
    }

    fn page_layout(
        pages: &[LoadedPage],
        rtl: bool,
        zoom: f32,
        fit: store::Fit,
        pan: Point<Pixels>,
        viewport: Bounds<Pixels>,
    ) -> Vec<(&LoadedPage, Bounds<Pixels>)> {
        let display_order: Vec<_> = if rtl {
            pages.iter().rev().collect()
        } else {
            pages.iter().collect()
        };
        let ratio: f32 = display_order
            .iter()
            .map(|page| page.width as f32 / page.height as f32)
            .sum();
        if ratio == 0.0 {
            return Vec::new();
        }
        let width = viewport.size.width.as_f32();
        let height = viewport.size.height.as_f32();
        let gap = GAP * display_order.len().saturating_sub(1) as f32;
        let width_fit = (width - gap).max(1.) / ratio;
        let display_height = match fit {
            store::Fit::Whole => height.min(width_fit),
            store::Fit::Width => width_fit,
            store::Fit::Height => height,
            store::Fit::Original => display_order
                .iter()
                .map(|page| page.original_height)
                .max()
                .unwrap_or(1) as f32,
        } * zoom;
        let total_width = display_height * ratio + gap;
        let mut x = (width - total_width) / 2. + pan.x.as_f32();
        let y = (height - display_height) / 2. + pan.y.as_f32();
        display_order
            .into_iter()
            .map(|page| {
                let page_width = display_height * page.width as f32 / page.height as f32;
                let bounds = Bounds::new(
                    viewport.origin + point(px(x), px(y)),
                    size(px(page_width), px(display_height)),
                );
                x += page_width + GAP;
                (page, bounds)
            })
            .collect()
    }
}

fn button(id: &'static str, text: impl Into<gpui::SharedString>) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px_3()
        .h(px(32.))
        .rounded_md()
        .bg(rgb(0x30343f))
        .text_color(rgb(0xe5e7ec))
        .hover(|s| s.bg(rgb(0x414859)))
        .cursor_pointer()
        .text_sm()
        .child(text.into())
}

impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.request_resolution_update(window, cx);
        if self.trace_frame {
            self.trace_frame = false;
            let request = self.request;
            let started = self.request_started;
            let first = self.cursor + 1;
            let reader = cx.weak_entity();
            window.on_next_frame(move |_, cx| {
                let _ = reader.update(cx, |reader, _| {
                    if reader.request == request {
                        reader.last_frame = request;
                        eprintln!(
                            "frame id={} first={} elapsed_us={}",
                            request,
                            first,
                            started.elapsed().as_micros()
                        );
                    }
                });
            });
        }
        let title = self
            .book
            .as_ref()
            .map(|book| {
                book.path
                    .file_name()
                    .unwrap_or(book.path.as_os_str())
                    .to_string_lossy()
                    .into_owned()
            })
            .unwrap_or_else(|| "Panelope".into());
        let message = self.error.map(ReaderError::message).or_else(|| {
            if self.opening || self.book.is_some() && self.pages.is_empty() {
                Some(rust_i18n::t!("reader.loading").to_string().into())
            } else if self.book.is_none() {
                Some(rust_i18n::t!("reader.empty").to_string().into())
            } else {
                None
            }
        });
        self.render_ui(window, cx, title, message)
    }
}

fn main() {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    gpui_platform::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            let saved = store::Store::load();
            saved.settings.language.apply();
            gpui_kit::component::Theme::change(
                if saved.settings.light {
                    gpui_kit::component::ThemeMode::Light
                } else {
                    gpui_kit::component::ThemeMode::Dark
                },
                None,
                cx,
            );
            let bounds = if saved.settings.restore_window {
                saved.session.window.map(store::WindowState::bounds)
            } else {
                None
            }
            .unwrap_or_else(|| {
                WindowBounds::Windowed(Bounds::centered(None, size(px(1120.), px(820.)), cx))
            });
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(bounds),
                    app_id: Some("io.github.sett4.panelope".into()),
                    window_min_size: Some(size(px(560.), px(380.))),
                    ..gpui_kit::component::TitleBar::window_options()
                },
                cx,
                |window, cx| cx.new(|cx| Reader::new(window, cx, path, saved)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
