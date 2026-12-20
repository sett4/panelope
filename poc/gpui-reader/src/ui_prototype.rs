use super::*;
use gpui::{AnyElement, Div, Stateful, svg};

const ACTIVITY_WIDTH: f32 = 48.;
const BAR_HEIGHT: f32 = 40.;
const HANDLE_WIDTH: f32 = 5.;
const SURFACE: u32 = 0x292b2e;
const TEXT: u32 = 0xdce0e4;
const ACCENT: u32 = 0x87a9ce;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Shelf,
    Pages,
    History,
    Bookmarks,
}

pub struct Prototype {
    pub enabled: bool,
    panel: Option<Panel>,
    width: f32,
    resizing: bool,
    slider_drag: bool,
    controls_visible: bool,
    viewport: Option<gpui::Size<Pixels>>,
    pub history: Vec<PathBuf>,
    bookmarks: Vec<PathBuf>,
}

impl Prototype {
    pub fn new() -> Self {
        Self {
            enabled: std::env::var_os("PANELOPE_UI_PROTOTYPE").is_some(),
            panel: Some(Panel::Shelf),
            width: 240.,
            resizing: false,
            slider_drag: false,
            controls_visible: false,
            viewport: None,
            history: Vec::new(),
            bookmarks: Vec::new(),
        }
    }
    pub fn panel_width(&self, window: &Window) -> f32 {
        self.width.min(
            (window.viewport_size().width.as_f32() - ACTIVITY_WIDTH - HANDLE_WIDTH - 160.)
                .max(100.),
        )
    }
    pub fn showing(&self, panel: Panel, window: &Window) -> bool {
        self.panel == Some(panel) && !window.is_fullscreen()
    }
    pub fn hide_overlay(&mut self) {
        self.controls_visible = false;
    }
    pub fn record(&mut self, path: PathBuf) {
        self.history.retain(|existing| existing != &path);
        self.history.insert(0, path);
    }
}

struct Tip(&'static str);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(0x15171a))
            .text_color(rgb(TEXT))
            .border_1()
            .border_color(rgb(0x555960))
            .rounded_md()
            .px_2()
            .py_1()
            .text_sm()
            .child(self.0)
    }
}
fn icon(id: &'static str, path: &'static str, tip: &'static str, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .when(active, |el| el.bg(rgb(0x384754)))
        .hover(|el| el.bg(rgb(0x42464d)))
        .child(
            svg()
                .path(path)
                .size(px(19.))
                .text_color(rgb(if active { ACCENT } else { TEXT })),
        )
        .tooltip(move |_, cx| cx.new(|_| Tip(tip)).into())
}

impl Reader {
    pub fn prototype_viewport(&self, window: &Window) -> (f32, f32) {
        if let Some(size) = self.prototype.viewport {
            return (size.width.as_f32().max(1.), size.height.as_f32().max(1.));
        }
        let viewport = window.viewport_size();
        let full = window.is_fullscreen();
        let side = if !full && self.prototype.panel.is_some() {
            self.prototype.panel_width(window) + HANDLE_WIDTH
        } else {
            0.
        };
        (
            (viewport.width.as_f32() - if full { 0. } else { ACTIVITY_WIDTH + side }).max(1.),
            (viewport.height.as_f32()
                - if full && !self.prototype.controls_visible {
                    0.
                } else {
                    BAR_HEIGHT * 2.
                })
            .max(1.),
        )
    }
    fn select_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.prototype.panel = if self.prototype.panel == Some(panel) {
            None
        } else {
            Some(panel)
        };
        self.shelf_visible = self.prototype.panel == Some(Panel::Shelf);
        let pages = self.prototype.panel == Some(Panel::Pages);
        if self.thumbnails.visible != pages {
            self.toggle_thumbnails(window, cx);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }
    fn pointer(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.prototype.resizing = false;
            self.prototype.slider_drag = false;
        }
        if self.prototype.resizing {
            let max_width =
                (window.viewport_size().width.as_f32() - ACTIVITY_WIDTH - HANDLE_WIDTH - 160.)
                    .max(160.);
            self.prototype.width =
                (event.position.x.as_f32() - ACTIVITY_WIDTH).clamp(160., max_width);
            cx.notify();
        }
        if self.prototype.slider_drag {
            self.seek(event.position.x.as_f32(), window, cx);
        }
        if window.is_fullscreen() {
            let y = event.position.y.as_f32();
            let controls_visible =
                y < BAR_HEIGHT + 6. || y > window.viewport_size().height.as_f32() - BAR_HEIGHT - 6.;
            if self.prototype.controls_visible != controls_visible {
                self.prototype.controls_visible = controls_visible;
                cx.notify();
            }
        }
    }
    fn seek(&mut self, x: f32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let width = (window.viewport_size().width.as_f32() - 350.).max(1.);
        let ratio = ((x - 184.) / width).clamp(0., 1.);
        let index = ((if self.rtl { 1. - ratio } else { ratio })
            * book.len().saturating_sub(1) as f32)
            .round() as usize;
        let target = self.frame_start(index);
        if self.cursor != target {
            self.forward = target > self.cursor;
            self.cursor = target;
            self.request_frame(window, cx);
        }
    }
    fn mark_book(&mut self, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let path = &book.path;
        if self.prototype.bookmarks.contains(path) {
            self.prototype.bookmarks.retain(|p| p != path);
        } else {
            self.prototype.bookmarks.push(path.clone());
        }
        cx.notify();
    }
    fn saved_panel(&self, panel: Panel, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (title, paths) = if panel == Panel::History {
            ("履歴", &self.prototype.history)
        } else {
            ("ブックマーク", &self.prototype.bookmarks)
        };
        div()
            .w(px(self.prototype.panel_width(window)))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(SURFACE))
            .child(
                div()
                    .h(px(40.))
                    .px_3()
                    .flex()
                    .items_center()
                    .text_sm()
                    .child(title),
            )
            .child(
                div()
                    .id("saved-books")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .children(paths.iter().enumerate().map(|(i, path)| {
                        let path = path.clone();
                        let label = path
                            .file_name()
                            .unwrap_or(path.as_os_str())
                            .to_string_lossy()
                            .into_owned();
                        let selected = self.book.as_ref().is_some_and(|book| book.path == path);
                        div()
                            .id(("saved-book", i))
                            .px_3()
                            .h(px(30.))
                            .flex()
                            .items_center()
                            .text_sm()
                            .cursor_pointer()
                            .when(selected, |el| el.bg(rgb(0x384754)))
                            .hover(|el| el.bg(rgb(0x42464d)))
                            .child(label)
                            .on_click(cx.listener(move |reader, _, window, cx| {
                                reader.open(path.clone(), window, cx);
                                window.focus(&reader.focus, cx);
                            }))
                    })),
            )
            .into_any_element()
    }
    fn top_bar(&self, title: String, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let full = window.is_fullscreen();
        let bookmarked = self
            .book
            .as_ref()
            .is_some_and(|b| self.prototype.bookmarks.contains(&b.path));
        div()
            .h(px(BAR_HEIGHT))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .bg(rgb(SURFACE))
            .border_b_1()
            .border_color(rgb(0x414449))
            .child(
                icon(
                    "open-file",
                    "icons/folder-open.svg",
                    "ファイルを開く",
                    false,
                )
                .on_click(cx.listener(|s, _, w, cx| s.choose(false, w, cx))),
            )
            .child(
                icon("open-folder", "icons/folder.svg", "フォルダーを開く", false)
                    .on_click(cx.listener(|s, _, w, cx| s.choose(true, w, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_sm()
                    .child(title),
            )
            .child(
                icon(
                    "bookmark-current",
                    "icons/bookmark.svg",
                    "ブックマークを切り替える",
                    bookmarked,
                )
                .on_click(cx.listener(|s, _, _, cx| s.mark_book(cx))),
            )
            .child(
                icon(
                    "mode",
                    if self.mode == Mode::Spread {
                        "icons/book-open.svg"
                    } else {
                        "icons/file-text.svg"
                    },
                    if self.mode == Mode::Spread {
                        "見開き → 単ページ"
                    } else {
                        "単ページ → 見開き"
                    },
                    self.mode == Mode::Spread,
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_mode(w, cx))),
            )
            .child(
                icon(
                    "direction",
                    if self.rtl {
                        "icons/arrow-left.svg"
                    } else {
                        "icons/arrow-right.svg"
                    },
                    if self.rtl {
                        "右開き → 左開き"
                    } else {
                        "左開き → 右開き"
                    },
                    false,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.rtl = !s.rtl;
                    cx.notify();
                })),
            )
            .child(
                icon(
                    "fullscreen",
                    if full {
                        "icons/minimize.svg"
                    } else {
                        "icons/maximize.svg"
                    },
                    "全画面切り替え (F11)",
                    false,
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.prototype.controls_visible = false;
                    w.toggle_fullscreen();
                    cx.notify();
                })),
            )
            .into_any_element()
    }
    fn bottom_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let (label, fraction) = self
            .book
            .as_ref()
            .map(|book| {
                let end = (self.cursor + self.frame_count()).min(book.len());
                let label = if end > self.cursor + 1 {
                    format!("{}–{} / {}", self.cursor + 1, end, book.len())
                } else {
                    format!("{} / {}", self.cursor + 1, book.len())
                };
                (
                    label,
                    self.cursor as f32 / book.len().saturating_sub(1).max(1) as f32,
                )
            })
            .unwrap_or(("— / —".into(), 0.));
        let ratio = if self.rtl { 1. - fraction } else { fraction };
        div()
            .h(px(BAR_HEIGHT))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .px_2()
            .bg(rgb(SURFACE))
            .border_t_1()
            .border_color(rgb(0x414449))
            .child(
                div()
                    .w(px(176.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        icon(
                            "left-page",
                            "icons/chevron-left.svg",
                            if self.rtl {
                                "次のページ"
                            } else {
                                "前のページ"
                            },
                            false,
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.navigate(s.rtl, w, cx))),
                    )
                    .child(
                        icon(
                            "right-page",
                            "icons/chevron-right.svg",
                            if self.rtl {
                                "前のページ"
                            } else {
                                "次のページ"
                            },
                            false,
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.navigate(!s.rtl, w, cx))),
                    )
                    .child(div().flex_1().truncate().text_sm().child(label)),
            )
            .child(
                div()
                    .id("page-slider")
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(32.))
                    .relative()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(div().w_full().h(px(3.)).rounded_md().bg(rgb(0x60656b)))
                    .child(
                        div()
                            .absolute()
                            .left(gpui::relative(ratio))
                            .ml(px(-5.))
                            .size(px(10.))
                            .rounded_full()
                            .bg(rgb(ACCENT)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, e: &MouseDownEvent, w, cx| {
                            s.prototype.slider_drag = true;
                            s.seek(e.position.x.as_f32(), w, cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .child(
                div()
                    .w(px(158.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_1()
                    .child(
                        icon("zoom-out", "icons/minus.svg", "縮小", false)
                            .on_click(cx.listener(|s, _, w, cx| s.change_zoom(0.8, w, cx))),
                    )
                    .child(
                        div()
                            .id("fit")
                            .w(px(74.))
                            .h(px(32.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .cursor_pointer()
                            .hover(|el| el.bg(rgb(0x42464d)))
                            .child(if self.zoom == 1. {
                                "フィット".to_string()
                            } else {
                                format!("{}%", (self.zoom * 100.).round() as i32)
                            })
                            .on_click(cx.listener(|s, _, w, cx| s.fit(w, cx))),
                    )
                    .child(
                        icon("zoom-in", "icons/plus.svg", "拡大", false)
                            .on_click(cx.listener(|s, _, w, cx| s.change_zoom(1.25, w, cx))),
                    ),
            )
            .into_any_element()
    }
    pub fn render_prototype(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        title: String,
        message: Option<String>,
    ) -> AnyElement {
        let full = window.is_fullscreen();
        let pages = self.pages.clone();
        let rtl = self.rtl;
        let zoom = self.zoom;
        let pan = self.pan;
        let previous_viewport = self.prototype.viewport;
        let reader = cx.weak_entity();
        let page_canvas = gpui::canvas(
            move |bounds, window, _| {
                if previous_viewport != Some(bounds.size) {
                    window.on_next_frame(move |_, cx| {
                        let _ = reader.update(cx, |reader, cx| {
                            if reader.prototype.viewport != Some(bounds.size) {
                                reader.prototype.viewport = Some(bounds.size);
                                if reader.trace {
                                    eprintln!(
                                        "ui_viewport width={} height={}",
                                        bounds.size.width.as_f32(),
                                        bounds.size.height.as_f32()
                                    );
                                }
                                cx.notify();
                            }
                        });
                    });
                }
            },
            move |bounds, _, window, _| {
                for (page, image_bounds) in Self::page_layout(&pages, rtl, zoom, pan, bounds) {
                    if let Err(error) = window.paint_image(
                        bounds,
                        image_bounds,
                        gpui::Corners::default(),
                        page.image.clone(),
                        0,
                        false,
                    ) {
                        eprintln!("page paint failed: {error:#}");
                    }
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let viewer = div()
            .id("viewer")
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .relative()
            .overflow_hidden()
            .bg(rgb(0x202224))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_scroll(cx.listener(Self::scroll))
            .child(page_canvas)
            .when_some(message, |el, msg| {
                el.child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgb(0x9da2a9))
                        .child(msg),
                )
            });
        let activity = div()
            .w(px(ACTIVITY_WIDTH))
            .flex_none()
            .h_full()
            .bg(rgb(0x1c1e20))
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_2()
            .children(
                [
                    (Panel::Shelf, "shelf", "icons/folder.svg", "本棚"),
                    (Panel::Pages, "pages", "icons/images.svg", "ページ"),
                    (Panel::History, "history", "icons/clock.svg", "履歴"),
                    (
                        Panel::Bookmarks,
                        "bookmarks",
                        "icons/bookmark.svg",
                        "ブックマーク",
                    ),
                ]
                .into_iter()
                .map(|(panel, id, path, label)| {
                    icon(id, path, label, self.prototype.panel == Some(panel))
                        .on_click(cx.listener(move |s, _, w, cx| s.select_panel(panel, w, cx)))
                }),
            );
        let panel = if full {
            None
        } else {
            self.prototype.panel.map(|p| match p {
                Panel::Shelf => self.render_shelf(window, cx).into_any_element(),
                Panel::Pages => self.render_thumbnails(window, cx).into_any_element(),
                _ => self.saved_panel(p, window, cx),
            })
        };
        let top = self.top_bar(title, window, cx);
        let bottom = self.bottom_bar(cx);
        let root = div()
            .id("prototype")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(Self::pointer))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| {
                    s.prototype.resizing = false;
                    s.prototype.slider_drag = false;
                }),
            )
            .on_drop(cx.listener(|s, paths: &ExternalPaths, w, cx| {
                if let Some(path) = paths.paths().first() {
                    s.open(path.clone(), w, cx)
                }
            }))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(rgb(0x202224))
            .text_color(rgb(TEXT));
        if full {
            root.when(self.prototype.controls_visible, |el| el.child(top))
                .child(viewer)
                .when(self.prototype.controls_visible, |el| el.child(bottom))
                .into_any_element()
        } else {
            root.child(top)
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .min_h(px(0.))
                        .overflow_hidden()
                        .child(activity)
                        .when_some(panel, |el, p| {
                            el.child(p).child(
                                div()
                                    .id("resize-panel")
                                    .w(px(HANDLE_WIDTH))
                                    .flex_none()
                                    .h_full()
                                    .bg(rgb(0x414449))
                                    .hover(|el| el.bg(rgb(ACCENT)))
                                    .cursor(gpui::CursorStyle::ResizeLeftRight)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|s, _, _, cx| {
                                            s.prototype.resizing = true;
                                            cx.stop_propagation();
                                        }),
                                    ),
                            )
                        })
                        .child(viewer),
                )
                .child(bottom)
                .into_any_element()
        }
    }
}
