mod book;
mod bookshelf;
mod cache;
mod exercise;
mod pdf;
mod thumbnails;
mod ui_prototype;

use book::Book;
use bookshelf::Bookshelf;
use cache::{LoadedPage, PageCache, PageKey};
use gpui::{
    App, Bounds, Context, ExternalPaths, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, PathPromptOptions, Pixels, Point, ScrollDelta, ScrollEvent, Subscription,
    Window, WindowBounds, WindowOptions, div, img, point, prelude::*, px, rgb, size,
};
use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Instant};

const TOOLBAR_HEIGHT: f32 = 52.0;
const STATUS_HEIGHT: f32 = 34.0;
const GAP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Single,
    Spread,
}

struct Reader {
    focus: FocusHandle,
    book: Option<Arc<Book>>,
    bookshelf: Bookshelf,
    shelf_visible: bool,
    prototype: ui_prototype::Prototype,
    thumbnails: thumbnails::Thumbnails,
    _tree_subscription: Subscription,
    cursor: usize,
    mode: Mode,
    rtl: bool,
    zoom: f32,
    pan: Point<Pixels>,
    last_mouse: Option<Point<Pixels>>,
    request: u64,
    book_epoch: u64,
    decoding: bool,
    cache: PageCache,
    attempted: HashSet<PageKey>,
    pdf_edge: Option<u32>,
    forward: bool,
    prefetch: bool,
    trace: bool,
    request_started: Instant,
    trace_frame: bool,
    last_frame: u64,
    opening: bool,
    pages: Vec<LoadedPage>,
    error: Option<String>,
}

impl Reader {
    fn new(window: &mut Window, cx: &mut Context<Self>, path: Option<PathBuf>) -> Self {
        window.set_window_title("Panelope GPUI PoC");
        let exercising = std::env::var_os("PANELOPE_EXERCISE").is_some();
        let trace = exercising || std::env::var_os("PANELOPE_TRACE").is_some();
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
            shelf_visible: !exercising,
            prototype: ui_prototype::Prototype::new(),
            thumbnails: thumbnails::Thumbnails::default(),
            _tree_subscription: tree_subscription,
            cursor: 0,
            mode: Mode::Single,
            rtl: true,
            zoom: 1.0,
            pan: point(px(0.), px(0.)),
            last_mouse: None,
            request: 0,
            book_epoch: 0,
            decoding: false,
            cache: PageCache::default(),
            attempted: HashSet::new(),
            pdf_edge: None,
            forward: true,
            prefetch: std::env::var("PANELOPE_PREFETCH").as_deref() != Ok("0"),
            trace,
            request_started: Instant::now(),
            trace_frame: false,
            last_frame: 0,
            opening: false,
            pages: Vec::new(),
            error: None,
        };
        if exercising {
            if let Some(path) = path {
                reader.open(path, window, cx);
            }
        } else if let Some(path) = path {
            let path = bookshelf::absolute(&path);
            if path.is_dir() {
                reader.set_library_root(path, true, window, cx);
            } else {
                let root = path.parent().unwrap_or(&path).to_owned();
                reader.set_library_root(root, false, window, cx);
                reader.open(path, window, cx);
            }
        } else {
            reader.set_library_root(bookshelf::default_root(), false, window, cx);
        }
        if exercising {
            exercise::start(window, cx);
        }
        reader
    }

    fn choose(&mut self, directories: bool, window: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: !directories,
            directories,
            multiple: false,
            prompt: Some("Open a book".into()),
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
                    this.error = Some(error.to_string());
                    cx.notify();
                }
                Err(error) => {
                    this.error = Some(error.to_string());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.request += 1;
        self.book_epoch += 1;
        let request = self.request;
        self.book = None;
        self.pdf_edge = None;
        self.forward = true;
        self.opening = true;
        self.error = None;
        self.pages.clear();
        self.cache.clear(window);
        self.thumbnails.reset(window);
        self.attempted.clear();
        self.trace_frame = false;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { Book::open(&path) });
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
                        this.book = Some(Arc::new(book));
                        if this.prototype.enabled {
                            this.prototype.record(path.clone());
                        }
                        this.reveal_book(path, window, cx);
                        this.cursor = this.frame_start(start);
                        this.request_frame(window, cx);
                    }
                    Err(error) => this.error = Some(format!("{error:#}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn frame_start(&self, page: usize) -> usize {
        if self.mode == Mode::Spread && page > 0 {
            1 + ((page - 1) / 2) * 2
        } else {
            page
        }
    }

    fn frame_count(&self) -> usize {
        if self.mode == Mode::Spread && self.cursor > 0 {
            2
        } else {
            1
        }
    }

    fn navigate(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let next = if forward {
            self.cursor + self.frame_count()
        } else {
            self.frame_start(self.cursor.saturating_sub(1))
        };
        if next < book.len() && next != self.cursor {
            self.forward = next > self.cursor;
            self.cursor = next;
            self.request_frame(window, cx);
        }
    }

    fn jump(&mut self, last: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let next = if last {
            self.frame_start(book.len() - 1)
        } else {
            0
        };
        if next != self.cursor {
            self.forward = next > self.cursor;
            self.cursor = next;
            self.request_frame(window, cx);
        }
    }

    fn toggle_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = if self.mode == Mode::Single {
            Mode::Spread
        } else {
            Mode::Single
        };
        self.cursor = self.frame_start(self.cursor);
        if self.book.is_some() {
            self.request_frame(window, cx);
        } else {
            cx.notify();
        }
    }

    fn frame_indices(&self, start: usize) -> Vec<usize> {
        let Some(book) = &self.book else {
            return Vec::new();
        };
        let count = if self.mode == Mode::Spread && start > 0 {
            2
        } else {
            1
        };
        (start..(start + count).min(book.len())).collect()
    }

    fn adjacent_frame(&self, start: usize, forward: bool) -> Option<usize> {
        let book = self.book.as_ref()?;
        let next = if forward {
            start + self.frame_indices(start).len()
        } else {
            if start == 0 {
                return None;
            }
            self.frame_start(start - 1)
        };
        (next < book.len()).then_some(next)
    }

    fn priority_pages(&self) -> Vec<PageKey> {
        let mut pages = self.frame_indices(self.cursor);
        if self.prefetch {
            let primary = self.adjacent_frame(self.cursor, self.forward);
            let opposite = self.adjacent_frame(self.cursor, !self.forward);
            pages.extend(
                primary
                    .into_iter()
                    .flat_map(|start| self.frame_indices(start)),
            );
            pages.extend(
                opposite
                    .into_iter()
                    .flat_map(|start| self.frame_indices(start)),
            );
            if let Some(second) = primary.and_then(|start| self.adjacent_frame(start, self.forward))
            {
                pages.extend(self.frame_indices(second));
            }
        }
        pages
            .into_iter()
            .map(|index| PageKey {
                index,
                edge: self.pdf_edge,
            })
            .collect()
    }

    fn current_keys(&self) -> Vec<PageKey> {
        self.frame_indices(self.cursor)
            .into_iter()
            .map(|index| PageKey {
                index,
                edge: self.pdf_edge,
            })
            .collect()
    }

    fn target_pdf_edge(&self, window: &Window) -> Option<u32> {
        if !self.book.as_ref().is_some_and(|book| book.is_pdf()) {
            return None;
        }
        let viewport = window.viewport_size();
        let width =
            (viewport.width.as_f32() - self.shelf_width(window) - self.thumbnail_width(window))
                .max(1.);
        let height = (viewport.height.as_f32() - TOOLBAR_HEIGHT - STATUS_HEIGHT).max(1.);
        let (width, height) = if self.prototype.enabled {
            self.prototype_viewport(window)
        } else {
            (width, height)
        };
        let edge = width.max(height) * window.scale_factor() * self.zoom;
        Some(((edge / 512.).ceil() as u32 * 512).clamp(512, book::MAX_TEXTURE_EDGE))
    }

    fn request_resolution_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.target_pdf_edge(window) != self.pdf_edge {
            self.request_pages(window, cx, true);
        }
    }

    fn request_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.thumbnails.reveal(self.cursor);
        self.request_pages(window, cx, false);
    }

    fn request_pages(&mut self, window: &mut Window, cx: &mut Context<Self>, keep_visible: bool) {
        self.pdf_edge = self.target_pdf_edge(window);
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
                self.pdf_edge.unwrap_or(0)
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
                    self.pdf_edge.unwrap_or(0)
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
                                let protected = rank.max(this.frame_indices(this.cursor).len());
                                let mut protected_keys = priority[..protected].to_vec();
                                protected_keys.extend(this.pages.iter().map(|page| page.key));
                                let dimensions = (page.width, page.height);
                                let inserted = this.cache.insert(page, &protected_keys, window);
                                if !inserted && rank < this.frame_indices(this.cursor).len() {
                                    this.error = Some("Current frame exceeds cache budget".into());
                                }
                                if this.trace {
                                    eprintln!("decode page={} elapsed_us={} inserted={} bytes={} entries={} evictions={} edge={} width={} height={}", index.index+1, duration.as_micros(), inserted, this.cache.bytes(), this.cache.len(), this.cache.evictions(), index.edge.unwrap_or(0), dimensions.0, dimensions.1);
                                }
                            }
                            Err(error) => {
                                if rank < this.frame_indices(this.cursor).len() {
                                    this.error = Some(format!("{error:#}"));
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
            "left" => self.navigate(self.rtl, window, cx),
            "right" => self.navigate(!self.rtl, window, cx),
            "space" | "pagedown" => self.navigate(true, window, cx),
            "pageup" => self.navigate(false, window, cx),
            "home" => self.jump(false, window, cx),
            "end" => self.jump(true, window, cx),
            "f11" => {
                self.prototype.hide_overlay();
                window.toggle_fullscreen();
            }
            "escape" if window.is_fullscreen() => {
                self.prototype.hide_overlay();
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
            self.navigate(delta < 0., window, cx);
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
            if self.zoom > 1.0 {
                self.pan += event.position - last;
                cx.notify();
            }
        }
    }

    fn page_layout(
        pages: &[LoadedPage],
        rtl: bool,
        zoom: f32,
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
        let display_height = height.min((width - gap).max(1.) / ratio) * zoom;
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

    fn render_pages(&self, width: f32, height: f32) -> Vec<gpui::AnyElement> {
        let viewport = Bounds::new(point(px(0.), px(0.)), size(px(width), px(height)));
        Self::page_layout(&self.pages, self.rtl, self.zoom, self.pan, viewport)
            .into_iter()
            .map(|(page, bounds)| {
                img(page.image.clone())
                    .absolute()
                    .left(bounds.origin.x)
                    .top(bounds.origin.y)
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .into_any_element()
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
        let viewport = window.viewport_size();
        let width =
            (viewport.width.as_f32() - self.shelf_width(window) - self.thumbnail_width(window))
                .max(1.);
        let height = (viewport.height.as_f32() - TOOLBAR_HEIGHT - STATUS_HEIGHT).max(1.);
        let status = self
            .book
            .as_ref()
            .map(|book| {
                let count = self.frame_count().min(book.len() - self.cursor);
                let page = if count == 2 {
                    format!("{}–{}", self.cursor + 1, self.cursor + count)
                } else {
                    format!("{}", self.cursor + 1)
                };
                format!("{} / {}    {}", page, book.len(), book.name(self.cursor))
            })
            .unwrap_or_else(|| "No book open".to_owned());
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
            .unwrap_or_else(|| "Panelope · GPUI PoC".into());
        let message = self.error.as_deref().map(str::to_owned).or_else(|| {
            if self.opening || self.book.is_some() && self.pages.is_empty() {
                Some("Loading…".into())
            } else if self.book.is_none() {
                Some("Open a folder, ZIP / CBZ, PDF, or image to start reading.".into())
            } else {
                None
            }
        });
        if self.prototype.enabled {
            return self.render_prototype(window, cx, title, message);
        }
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_drop(cx.listener(|reader, paths: &ExternalPaths, window, cx| {
                if let Some(path) = paths.paths().first() {
                    if reader.trace {
                        eprintln!(
                            "external_drop path={} count={}",
                            path.display(),
                            paths.paths().len()
                        );
                    }
                    reader.open(path.clone(), window, cx);
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x17191d))
            .text_color(rgb(0xe5e7ec))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .h(px(TOOLBAR_HEIGHT))
                    .bg(rgb(0x23262e))
                    .child(
                        button("shelf-toggle", "Shelf")
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_shelf(w, cx))),
                    )
                    .child(
                        button("thumbnails-toggle", "Pages")
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_thumbnails(w, cx))),
                    )
                    .child(
                        button("open", "Open file")
                            .on_click(cx.listener(|s, _, w, cx| s.choose(false, w, cx))),
                    )
                    .child(
                        button("folder", "Open folder")
                            .on_click(cx.listener(|s, _, w, cx| s.choose(true, w, cx))),
                    )
                    .child(div().flex_1().overflow_hidden().text_sm().child(title))
                    .child(
                        button("previous", "Previous")
                            .on_click(cx.listener(|s, _, w, cx| s.navigate(false, w, cx))),
                    )
                    .child(
                        button("next", "Next")
                            .on_click(cx.listener(|s, _, w, cx| s.navigate(true, w, cx))),
                    )
                    .child(
                        button(
                            "mode",
                            if self.mode == Mode::Single {
                                "Single"
                            } else {
                                "Spread"
                            },
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.toggle_mode(w, cx))),
                    )
                    .child(
                        button("direction", if self.rtl { "RTL" } else { "LTR" }).on_click(
                            cx.listener(|s, _, _, cx| {
                                s.rtl = !s.rtl;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        button("out", "−")
                            .on_click(cx.listener(|s, _, w, cx| s.change_zoom(0.8, w, cx))),
                    )
                    .child(
                        button("fit", format!("{}%", (self.zoom * 100.).round() as i32))
                            .on_click(cx.listener(|s, _, w, cx| s.fit(w, cx))),
                    )
                    .child(
                        button("in", "+")
                            .on_click(cx.listener(|s, _, w, cx| s.change_zoom(1.25, w, cx))),
                    )
                    .child(button("fullscreen", "Full").on_click(|_, w, _| w.toggle_fullscreen())),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_hidden()
                    .when(self.shelf_visible, |row| {
                        row.child(self.render_shelf(window, cx))
                    })
                    .child(
                        div()
                            .id("viewer")
                            .relative()
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_hidden()
                            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
                            .on_mouse_move(cx.listener(Self::mouse_move))
                            .on_scroll(cx.listener(Self::scroll))
                            .children(self.render_pages(width, height))
                            .when_some(message, |element, message| {
                                element.child(
                                    div()
                                        .size_full()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_color(rgb(0xa3a9b7))
                                        .child(message),
                                )
                            }),
                    )
                    .when(self.thumbnails.visible, |row| {
                        row.child(self.render_thumbnails(window, cx))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(px(STATUS_HEIGHT))
                    .items_center()
                    .px_3()
                    .bg(rgb(0x23262e))
                    .text_sm()
                    .text_color(rgb(0xb5bac6))
                    .child(div().flex_1().child(status))
                    .child("Arrows · Ctrl+wheel · F11"),
            )
            .into_any_element()
    }
}

fn main() {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    gpui_platform::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);
            let bounds = Bounds::centered(None, size(px(1120.), px(820.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: std::env::var_os("PANELOPE_UI_PROTOTYPE")
                        .map(|_| size(px(560.), px(380.))),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Reader::new(window, cx, path)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
