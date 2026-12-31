use super::*;
use crate::store::ReadingProgress;
use gpui::{AnyElement, Corners, Decorations, Div, Stateful, svg};
use gpui_kit::component::{TitleBar, window_corner_radii};

const ACTIVITY_WIDTH: f32 = 48.;
const BAR_HEIGHT: f32 = 40.;
const PAGE_CONTROLS_WIDTH: f32 = 176.;
const PLAYBACK_CONTROLS_WIDTH: f32 = 214.;
const BAR_PADDING: f32 = 8.;
const HANDLE_WIDTH: f32 = 5.;
const SURFACE: u32 = 0x292b2e;
const TEXT: u32 = 0xdce0e4;
const ACCENT: u32 = 0x87a9ce;

fn progress_marker(progress: ReadingProgress) -> &'static str {
    match progress {
        ReadingProgress::Unread => "",
        ReadingProgress::Reading => "◐",
        ReadingProgress::Completed => "✓",
    }
}

pub(super) fn progress_indicator(progress: ReadingProgress) -> Stateful<Div> {
    div()
        .id("reading-progress")
        .w(px(16.))
        .flex_none()
        .flex()
        .justify_center()
        .text_xs()
        .child(progress_marker(progress))
        .tooltip(move |_, cx| cx.new(|_| Tip(progress.label().into())).into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Shelf,
    Pages,
    History,
    Bookmarks,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsCategory {
    General,
    Appearance,
    Reading,
}

#[derive(Clone, Copy)]
enum Setting {
    Language,
    RestoreBook,
    RestoreWindow,
    RestoreLibrary,
    Theme,
    Background,
    Direction,
    Mode,
    Fit,
    Cover,
    Landscape,
    Split,
}

#[cfg(any(target_os = "linux", windows))]
pub enum UpdateCheck {
    Automatic,
    Manual,
}

#[cfg(any(target_os = "linux", windows))]
enum UpdateState {
    Unsupported,
    Idle,
    Checking,
    Current,
    Available(crate::update::UpdateRelease),
    Installing,
    Installed(crate::update::InstalledUpdate),
    RestartFailed(crate::update::InstalledUpdate),
    Failed,
}

pub struct ReaderUi {
    panel: Option<Panel>,
    width: f32,
    resizing: bool,
    slider_drag: bool,
    controls_visible: bool,
    autoplay_menu: bool,
    viewport: Option<gpui::Size<Pixels>>,
    settings: bool,
    settings_category: SettingsCategory,
    display_controls: bool,
    #[cfg(any(target_os = "linux", windows))]
    update: UpdateState,
    pub store: crate::store::Store,
}

impl ReaderUi {
    pub fn new(store: crate::store::Store) -> Self {
        Self {
            panel: Some(Panel::Shelf),
            width: 240.,
            resizing: false,
            slider_drag: false,
            controls_visible: false,
            autoplay_menu: false,
            viewport: None,
            settings: false,
            settings_category: SettingsCategory::General,
            display_controls: false,
            #[cfg(any(target_os = "linux", windows))]
            update: if crate::update::installation_path().is_some() {
                UpdateState::Idle
            } else {
                UpdateState::Unsupported
            },
            store,
        }
    }

    fn update_available(&self) -> bool {
        #[cfg(any(target_os = "linux", windows))]
        return matches!(self.update, UpdateState::Available(_));
        #[cfg(not(any(target_os = "linux", windows)))]
        false
    }

    fn show_update_badge(&self) -> bool {
        #[cfg(any(target_os = "linux", windows))]
        return self.update_available()
            || matches!(
                self.update,
                UpdateState::Installed(_) | UpdateState::RestartFailed(_)
            );
        #[cfg(not(any(target_os = "linux", windows)))]
        false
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
        self.autoplay_menu = false;
    }
    pub fn close_autoplay_menu(&mut self) -> bool {
        std::mem::take(&mut self.autoplay_menu)
    }
    pub fn record(&mut self, path: PathBuf) {
        self.store
            .library
            .history
            .retain(|existing| existing != &path);
        self.store.library.history.insert(0, path.clone());
        self.store.session.last_book = Some(path);
        if self.store.save_session().is_err() {
            tracing::error!(event = "session_save_failed");
        }
    }
}

struct Tip(gpui::SharedString);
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
            .child(self.0.clone())
    }
}
pub(super) fn icon(
    light: bool,
    id: &'static str,
    path: &'static str,
    tip: String,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .when(active, |el| {
            el.bg(rgb(if light { 0xd4e5f5 } else { 0x384754 }))
        })
        .hover(|el| el.bg(rgb(if light { 0xdce1e7 } else { 0x42464d })))
        .child(svg().path(path).size(px(19.)).text_color(rgb(if light {
            if active { 0x245d92 } else { 0x343b44 }
        } else if active {
            ACCENT
        } else {
            TEXT
        })))
        .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone().into())).into())
}

fn titlebar_control(control: Stateful<Div>, integrated: bool) -> Stateful<Div> {
    control.when(integrated, |el| {
        // Keep toolbar clicks out of the Windows caption drag region.
        el.when(cfg!(target_os = "windows"), |el| el.occlude())
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .on_click(|_, _, cx| cx.stop_propagation())
    })
}

impl Reader {
    fn needs_title_bar(window: &Window) -> bool {
        // GPUI hides the native Windows title bar but reports server decorations.
        !window.is_fullscreen()
            && (cfg!(target_os = "windows")
                || matches!(window.window_decorations(), Decorations::Client { .. }))
    }

    pub fn ui_viewport(&self, window: &Window) -> (f32, f32) {
        if let Some(size) = self.ui.viewport {
            return (size.width.as_f32().max(1.), size.height.as_f32().max(1.));
        }
        let viewport = window.viewport_size();
        let full = window.is_fullscreen();
        let side = if !full && self.ui.panel.is_some() {
            self.ui.panel_width(window) + HANDLE_WIDTH
        } else {
            0.
        };
        (
            (viewport.width.as_f32() - if full { 0. } else { ACTIVITY_WIDTH + side }).max(1.),
            (viewport.height.as_f32()
                - if full && !self.ui.controls_visible {
                    0.
                } else {
                    BAR_HEIGHT * (if self.ui.display_controls { 3. } else { 2. })
                })
            .max(1.),
        )
    }
    fn select_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        let was_settings = self.ui.settings;
        self.ui.settings = false;
        self.ui.panel = if self.ui.panel == Some(panel) && !was_settings {
            None
        } else {
            Some(panel)
        };
        self.shelf_visible = self.ui.panel == Some(Panel::Shelf);
        let pages = self.ui.panel == Some(Panel::Pages);
        if self.thumbnails.visible != pages {
            self.toggle_thumbnails(window, cx);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }
    fn pointer(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.ui.resizing = false;
            self.ui.slider_drag = false;
        }
        if self.ui.resizing {
            let max_width =
                (window.viewport_size().width.as_f32() - ACTIVITY_WIDTH - HANDLE_WIDTH - 160.)
                    .max(160.);
            self.ui.width = (event.position.x.as_f32() - ACTIVITY_WIDTH).clamp(160., max_width);
            cx.notify();
        }
        if self.ui.slider_drag {
            self.seek(event.position.x.as_f32(), window, cx);
        }
        if window.is_fullscreen() {
            let y = event.position.y.as_f32();
            let top_height = if self.ui.controls_visible && self.ui.display_controls {
                2. * BAR_HEIGHT
            } else {
                BAR_HEIGHT
            };
            let controls_visible = self.ui.autoplay_menu
                || y < top_height + 6.
                || y > window.viewport_size().height.as_f32() - BAR_HEIGHT - 6.;
            if self.ui.controls_visible != controls_visible {
                self.ui.controls_visible = controls_visible;
                cx.notify();
            }
        }
    }
    fn seek(&mut self, x: f32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let width = (window.viewport_size().width.as_f32()
            - PAGE_CONTROLS_WIDTH
            - PLAYBACK_CONTROLS_WIDTH
            - 2. * BAR_PADDING)
            .max(1.);
        let ratio = ((x - PAGE_CONTROLS_WIDTH - BAR_PADDING) / width).clamp(0., 1.);
        let index = ((if self.rtl { 1. - ratio } else { ratio })
            * book.len().saturating_sub(1) as f32)
            .round() as usize;
        let target = self.frame_start(index);
        if self.cursor != target {
            self.forward = target > self.cursor;
            self.select_page(target);
            self.request_frame(window, cx);
        }
    }
    fn mark_book(&mut self, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let path = &book.path;
        if self.ui.store.library.bookmarks.contains(path) {
            self.ui.store.library.bookmarks.retain(|p| p != path);
        } else {
            self.ui.store.library.bookmarks.push(path.clone());
        }
        if self.ui.store.save_library().is_err() {
            tracing::error!(event = "library_save_failed");
        }
        cx.notify();
    }
    fn saved_panel(&self, panel: Panel, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let light = self.ui.store.settings.light;
        let (title, paths) = if panel == Panel::History {
            (
                rust_i18n::t!("panel.history").to_string(),
                &self.ui.store.library.history,
            )
        } else {
            (
                rust_i18n::t!("panel.bookmarks").to_string(),
                &self.ui.store.library.bookmarks,
            )
        };
        div()
            .w(px(self.ui.panel_width(window)))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(if self.ui.store.settings.light {
                0xe9ecf0
            } else {
                SURFACE
            }))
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
                        let progress = self.ui.store.progress(&path);
                        let resume_path = path.clone();
                        div()
                            .id(("saved-book", i))
                            .px_3()
                            .h(px(30.))
                            .flex()
                            .items_center()
                            .text_sm()
                            .cursor_pointer()
                            .when(selected, |el| {
                                el.bg(rgb(if self.ui.store.settings.light {
                                    0xd4e5f5
                                } else {
                                    0x384754
                                }))
                            })
                            .hover(move |el| el.bg(rgb(if light { 0xdce1e7 } else { 0x42464d })))
                            .child(div().flex_1().truncate().child(label))
                            .child(progress_indicator(progress))
                            .child(
                                div()
                                    .id(("resume", i))
                                    .px_1()
                                    .child(rust_i18n::t!("book.resume").to_string())
                                    .on_click(cx.listener(move |reader, _, window, cx| {
                                        cx.stop_propagation();
                                        reader.open_at(
                                            resume_path.clone(),
                                            OpenMode::Resume,
                                            window,
                                            cx,
                                        );
                                    })),
                            )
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
        let integrated = Self::needs_title_bar(window);
        let settings = self.ui.settings && !full;
        let light = self.ui.store.settings.light;
        let toolbar_icon = |id, path, tip, active| {
            titlebar_control(icon(light, id, path, tip, active), integrated)
        };
        let bookmarked = self
            .book
            .as_ref()
            .is_some_and(|b| self.ui.store.library.bookmarks.contains(&b.path));
        let row = div()
            .when(!integrated, |el| {
                el.h(px(BAR_HEIGHT))
                    .w_full()
                    .flex_none()
                    .bg(rgb(if light { 0xe9ecf0 } else { SURFACE }))
                    .when(!settings, |el| {
                        el.border_b_1()
                            .border_color(rgb(if light { 0xc2c7ce } else { 0x414449 }))
                    })
            })
            .flex()
            .items_center()
            .gap_1()
            .px_2();
        let row = if settings {
            row.justify_between()
                .child(rust_i18n::t!("settings.title").to_string())
                .child(
                    titlebar_control(
                        button(
                            "settings-close",
                            rust_i18n::t!("settings.close").to_string(),
                        ),
                        integrated,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.ui.settings = false;
                        cx.notify();
                    })),
                )
        } else {
            row.child(
                toolbar_icon(
                    "open-file",
                    "icons/folder-open.svg",
                    rust_i18n::t!("toolbar.open_file").to_string(),
                    false,
                )
                .on_click(cx.listener(|s, _, w, cx| s.choose(false, w, cx))),
            )
            .child(
                toolbar_icon(
                    "open-folder",
                    "icons/folder.svg",
                    rust_i18n::t!("toolbar.open_folder").to_string(),
                    false,
                )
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
                toolbar_icon(
                    "previous-book",
                    "icons/chevrons-left.svg",
                    rust_i18n::t!("toolbar.previous_book").to_string(),
                    false,
                )
                .on_click(cx.listener(|s, _, w, cx| s.move_book(false, w, cx))),
            )
            .child(
                toolbar_icon(
                    "next-book",
                    "icons/chevrons-right.svg",
                    rust_i18n::t!("toolbar.next_book").to_string(),
                    false,
                )
                .on_click(cx.listener(|s, _, w, cx| s.move_book(true, w, cx))),
            )
            .child(
                toolbar_icon(
                    "bookmark-current",
                    "icons/bookmark.svg",
                    rust_i18n::t!("toolbar.bookmark").to_string(),
                    bookmarked,
                )
                .on_click(cx.listener(|s, _, _, cx| s.mark_book(cx))),
            )
            .child(
                toolbar_icon(
                    "mode",
                    if self.mode == Mode::Spread {
                        "icons/book-open.svg"
                    } else {
                        "icons/file-text.svg"
                    },
                    if self.mode == Mode::Spread {
                        rust_i18n::t!("toolbar.single").to_string()
                    } else {
                        rust_i18n::t!("toolbar.spread").to_string()
                    },
                    self.mode == Mode::Spread,
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_mode(w, cx))),
            )
            .child(
                toolbar_icon(
                    "direction",
                    if self.rtl {
                        "icons/arrow-left.svg"
                    } else {
                        "icons/arrow-right.svg"
                    },
                    if self.rtl {
                        rust_i18n::t!("toolbar.left_to_right").to_string()
                    } else {
                        rust_i18n::t!("toolbar.right_to_left").to_string()
                    },
                    false,
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.rtl = !s.rtl;
                    s.update_layout(w, cx);
                })),
            )
            .child(
                toolbar_icon(
                    "display-options",
                    "icons/sliders-horizontal.svg",
                    rust_i18n::t!("toolbar.display").to_string(),
                    self.ui.display_controls,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.ui.display_controls = !s.ui.display_controls;
                    cx.notify();
                })),
            )
            .child(
                toolbar_icon(
                    "fullscreen",
                    if full {
                        "icons/minimize.svg"
                    } else {
                        "icons/maximize.svg"
                    },
                    rust_i18n::t!("toolbar.fullscreen").to_string(),
                    false,
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.ui.hide_overlay();
                    w.toggle_fullscreen();
                    cx.notify();
                })),
            )
        };
        if integrated {
            let colors = theme::current(cx);
            let (background, foreground) = if window.is_window_active() {
                (colors.title_bar_background, colors.foreground)
            } else {
                (
                    colors.title_bar_inactive_background,
                    colors.muted_foreground,
                )
            };
            TitleBar::new()
                .h(px(BAR_HEIGHT))
                .bg(background)
                .text_color(foreground)
                // TitleBar uses intrinsic sizing, so a long title can push the window controls out.
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w(px(0.))
                        .h_full()
                        .child(row.absolute().top_0().left_0().size_full()),
                )
                .into_any_element()
        } else {
            row.into_any_element()
        }
    }
    fn display_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .h(px(BAR_HEIGHT))
            .flex_none()
            .bg(rgb(if self.ui.store.settings.light {
                0xe9ecf0
            } else {
                SURFACE
            }))
            .child(
                button(
                    "cover",
                    rust_i18n::t!(
                        "reading.cover_toggle",
                        state = if self.layout.cover_alone {
                            "✓"
                        } else {
                            "−"
                        }
                    )
                    .to_string(),
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.layout.cover_alone = !s.layout.cover_alone;
                    s.spread_offsets.clear();
                    s.update_layout(w, cx);
                })),
            )
            .child(
                button(
                    "landscape",
                    rust_i18n::t!(
                        "reading.landscape_toggle",
                        state = if self.layout.landscape_alone {
                            "✓"
                        } else {
                            "−"
                        }
                    )
                    .to_string(),
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.layout.landscape_alone = !s.layout.landscape_alone;
                    s.spread_offsets.clear();
                    s.update_layout(w, cx);
                })),
            )
            .child(
                button(
                    "split",
                    rust_i18n::t!(
                        "reading.split_toggle",
                        state = if self.layout.split { "✓" } else { "−" }
                    )
                    .to_string(),
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.layout.split = !s.layout.split;
                    s.spread_offsets.clear();
                    s.update_layout(w, cx);
                })),
            )
            .child(
                button(
                    "offset",
                    rust_i18n::t!(
                        "reading.offset_toggle",
                        state = if self.layout.offset { "✓" } else { "−" }
                    )
                    .to_string(),
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.layout.offset = !s.layout.offset;
                    s.spread_offsets.clear();
                    s.update_layout(w, cx);
                })),
            )
            .into_any_element()
    }

    fn bottom_bar(&self, radii: &Corners<Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let light = self.ui.store.settings.light;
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
                    if self.frame_cursor + 1 == self.frames.len() {
                        rust_i18n::t!("reader.end", label = label).to_string()
                    } else {
                        label
                    },
                    self.cursor as f32 / book.len().saturating_sub(1).max(1) as f32,
                )
            })
            .unwrap_or(("— / —".into(), 0.));
        let ratio = if self.rtl { 1. - fraction } else { fraction };
        div()
            .h(px(BAR_HEIGHT))
            .w_full()
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .flex_none()
            .flex()
            .items_center()
            .px_2()
            .bg(rgb(if self.ui.store.settings.light {
                0xe9ecf0
            } else {
                SURFACE
            }))
            .border_t_1()
            .border_color(rgb(if self.ui.store.settings.light {
                0xc2c7ce
            } else {
                0x414449
            }))
            .child(
                div()
                    .w(px(PAGE_CONTROLS_WIDTH))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        icon(
                            self.ui.store.settings.light,
                            "left-page",
                            "icons/chevron-left.svg",
                            if self.rtl {
                                rust_i18n::t!("toolbar.next_page").to_string()
                            } else {
                                rust_i18n::t!("toolbar.previous_page").to_string()
                            },
                            false,
                        )
                        .on_click(cx.listener(
                            |s, event: &gpui::ClickEvent, w, cx| {
                                s.navigate(s.rtl, event.modifiers().shift, w, cx)
                            },
                        )),
                    )
                    .child(
                        icon(
                            self.ui.store.settings.light,
                            "right-page",
                            "icons/chevron-right.svg",
                            if self.rtl {
                                rust_i18n::t!("toolbar.previous_page").to_string()
                            } else {
                                rust_i18n::t!("toolbar.next_page").to_string()
                            },
                            false,
                        )
                        .on_click(cx.listener(
                            |s, event: &gpui::ClickEvent, w, cx| {
                                s.navigate(!s.rtl, event.modifiers().shift, w, cx)
                            },
                        )),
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
                            s.ui.slider_drag = true;
                            s.seek(e.position.x.as_f32(), w, cx);
                            cx.stop_propagation();
                        }),
                    ),
            )
            .child(
                div()
                    .w(px(PLAYBACK_CONTROLS_WIDTH))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(
                                icon(
                                    light,
                                    "autoplay",
                                    if self.autoplay {
                                        "icons/pause.svg"
                                    } else {
                                        "icons/play.svg"
                                    },
                                    rust_i18n::t!(
                                        "toolbar.autoplay",
                                        seconds = self.ui.store.settings.autoplay_interval()
                                    )
                                    .to_string(),
                                    self.autoplay,
                                )
                                .on_click(cx.listener(|s, _, w, cx| s.toggle_autoplay(w, cx))),
                            )
                            .child(
                                icon(
                                    light,
                                    "autoplay-menu",
                                    "icons/chevron-down.svg",
                                    rust_i18n::t!("toolbar.autoplay_interval").to_string(),
                                    self.ui.autoplay_menu,
                                )
                                .w(px(24.))
                                .on_click(cx.listener(
                                    |s, _, _, cx| {
                                        s.ui.autoplay_menu = !s.ui.autoplay_menu;
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(
                        icon(
                            self.ui.store.settings.light,
                            "zoom-out",
                            "icons/minus.svg",
                            rust_i18n::t!("toolbar.zoom_out").to_string(),
                            false,
                        )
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
                            .hover(move |el| el.bg(rgb(if light { 0xdce1e7 } else { 0x42464d })))
                            .child(if self.zoom == 1. {
                                self.fit_mode.label().to_string()
                            } else {
                                format!("{}%", (self.zoom * 100.).round() as i32)
                            })
                            .on_click(cx.listener(|s, _, w, cx| s.change_fit(w, cx))),
                    )
                    .child(
                        icon(
                            self.ui.store.settings.light,
                            "zoom-in",
                            "icons/plus.svg",
                            rust_i18n::t!("toolbar.zoom_in").to_string(),
                            false,
                        )
                        .on_click(cx.listener(|s, _, w, cx| s.change_zoom(1.25, w, cx))),
                    ),
            )
            .into_any_element()
    }
    fn set_autoplay_interval(&mut self, seconds: u64, window: &mut Window, cx: &mut Context<Self>) {
        let seconds = seconds.clamp(1, 600);
        if self.ui.store.settings.autoplay_seconds != seconds {
            self.ui.store.settings.autoplay_seconds = seconds;
            if self.ui.store.save_settings().is_err() {
                tracing::error!(event = "settings_save_failed");
            }
            self.restart_autoplay(window, cx);
        }
        cx.notify();
    }

    fn autoplay_menu(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let light = self.ui.store.settings.light;
        let seconds = self.ui.store.settings.autoplay_interval();
        let hover = rgb(if light { 0xdce1e7 } else { 0x42464d });
        div()
            .id("autoplay-interval-menu")
            .absolute()
            .bottom(px(BAR_HEIGHT))
            .right(px(158.))
            .w(px(156.))
            .p_1()
            .bg(rgb(if light { 0xf1f3f5 } else { SURFACE }))
            .border_1()
            .border_color(rgb(if light { 0xc2c7ce } else { 0x555960 }))
            .rounded_md()
            .occlude()
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                s.ui.close_autoplay_menu();
                cx.stop_propagation();
                cx.notify();
            }))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("autoplay-interval-options")
                    .max_h(px((window.viewport_size().height.as_f32()
                        - BAR_HEIGHT
                        - 76.)
                        .max(30.)))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children((5u64..=20).chain([30, 60]).map(|value| {
                        div()
                            .id(("autoplay-interval", value as usize))
                            .flex_none()
                            .h(px(30.))
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .rounded_md()
                            .cursor_pointer()
                            .hover(move |el| el.bg(hover))
                            .child(div().w(px(16.)).child(if seconds == value {
                                "✓"
                            } else {
                                ""
                            }))
                            .child(rust_i18n::t!("toolbar.seconds", seconds = value).to_string())
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.ui.close_autoplay_menu();
                                s.set_autoplay_interval(value, w, cx);
                            }))
                    })),
            )
            .child(
                div()
                    .border_t_1()
                    .border_color(rgb(if light { 0xc2c7ce } else { 0x555960 }))
                    .pt_1()
                    .px_1()
                    .text_sm()
                    .child(rust_i18n::t!("toolbar.custom_interval").to_string())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                icon(
                                    light,
                                    "interval-decrease",
                                    "icons/minus.svg",
                                    rust_i18n::t!("toolbar.interval_decrease").to_string(),
                                    false,
                                )
                                .on_click(cx.listener(
                                    |s, _, w, cx| {
                                        s.set_autoplay_interval(
                                            s.ui.store
                                                .settings
                                                .autoplay_interval()
                                                .saturating_sub(1),
                                            w,
                                            cx,
                                        )
                                    },
                                )),
                            )
                            .child(rust_i18n::t!("toolbar.seconds", seconds = seconds).to_string())
                            .child(
                                icon(
                                    light,
                                    "interval-increase",
                                    "icons/plus.svg",
                                    rust_i18n::t!("toolbar.interval_increase").to_string(),
                                    false,
                                )
                                .on_click(cx.listener(
                                    |s, _, w, cx| {
                                        s.set_autoplay_interval(
                                            s.ui.store.settings.autoplay_interval() + 1,
                                            w,
                                            cx,
                                        )
                                    },
                                )),
                            ),
                    ),
            )
    }

    fn change_setting(&mut self, setting: Setting, reset: bool, cx: &mut Context<Self>) {
        let settings = &mut self.ui.store.settings;
        let defaults = &mut settings.defaults;
        match setting {
            Setting::Language => {
                settings.language = if reset {
                    Default::default()
                } else {
                    settings.language.next()
                };
                settings.language.apply();
                self.bookshelf.rebuild(cx);
            }
            Setting::RestoreBook => settings.restore_book = !reset && !settings.restore_book,
            Setting::RestoreWindow => settings.restore_window = !reset && !settings.restore_window,
            Setting::RestoreLibrary => {
                settings.restore_library = reset || !settings.restore_library
            }
            Setting::Theme => {
                settings.light = !reset && !settings.light;
                gpui_kit::component::Theme::change(
                    if settings.light {
                        gpui_kit::component::ThemeMode::Light
                    } else {
                        gpui_kit::component::ThemeMode::Dark
                    },
                    None,
                    cx,
                );
            }
            Setting::Background => settings.white_background = !reset && !settings.white_background,
            Setting::Direction => defaults.rtl = reset || !defaults.rtl,
            Setting::Mode => defaults.spread = !reset && !defaults.spread,
            Setting::Fit => {
                defaults.fit = if reset {
                    crate::store::Fit::Whole
                } else {
                    defaults.fit.next()
                }
            }
            Setting::Cover => defaults.layout.cover_alone = reset || !defaults.layout.cover_alone,
            Setting::Landscape => {
                defaults.layout.landscape_alone = reset || !defaults.layout.landscape_alone
            }
            Setting::Split => defaults.layout.split = !reset && !defaults.layout.split,
        }
        if self.ui.store.save_settings().is_err() {
            tracing::error!(event = "settings_save_failed");
        }
        cx.notify();
    }

    #[cfg(any(target_os = "linux", windows))]
    pub fn check_update(&mut self, kind: UpdateCheck, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(
            self.ui.update,
            UpdateState::Idle | UpdateState::Current | UpdateState::Failed
        ) {
            return;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|elapsed| elapsed.as_secs());
        if let Some(now) = now {
            if matches!(kind, UpdateCheck::Automatic)
                && !crate::update::automatic_check_due(
                    self.ui.store.session.last_update_check_unix_seconds,
                    now,
                )
            {
                return;
            }
            self.ui.store.session.last_update_check_unix_seconds = Some(now);
            if let Err(error) = self.ui.store.save_session() {
                eprintln!("Cannot save update check time: {error:#}");
            }
        }
        self.ui.update = UpdateState::Checking;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { crate::update::check() });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, _, cx| {
                this.ui.update = match result {
                    Ok(Some(release)) => UpdateState::Available(release),
                    Ok(None) => UpdateState::Current,
                    Err(error) => {
                        eprintln!("Update check failed: {error:#}");
                        UpdateState::Failed
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(any(target_os = "linux", windows))]
    fn install_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let UpdateState::Available(release) = &self.ui.update else {
            return;
        };
        let release = release.clone();
        self.ui.update = UpdateState::Installing;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { crate::update::install(&release) });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = this.update_in(cx, |this, _, cx| {
                this.ui.update = match result {
                    Ok(path) => UpdateState::Installed(path),
                    Err(error) => {
                        eprintln!("Update installation failed: {error:#}");
                        UpdateState::Failed
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }

    #[cfg(any(target_os = "linux", windows))]
    fn restart_updated(&mut self, cx: &mut Context<Self>) {
        let state = std::mem::replace(&mut self.ui.update, UpdateState::Installing);
        let (UpdateState::Installed(mut path) | UpdateState::RestartFailed(mut path)) = state
        else {
            self.ui.update = state;
            return;
        };
        if !self.save_reading() {
            self.ui.update = UpdateState::RestartFailed(path);
            cx.notify();
            return;
        }
        if let Err(error) = self.ui.store.save_session() {
            eprintln!("Cannot save session: {error:#}");
            self.ui.update = UpdateState::RestartFailed(path);
            cx.notify();
            return;
        }
        match crate::update::restart(&mut path) {
            Ok(()) => cx.quit(),
            Err(error) => {
                eprintln!("Update restart failed: {error:#}");
                self.ui.update = UpdateState::RestartFailed(path);
                cx.notify();
            }
        }
    }

    fn version_info(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .py_3()
            .when(cfg!(any(target_os = "linux", windows)), |el| {
                el.child(
                    div()
                        .text_sm()
                        .child(rust_i18n::t!("update.title").to_string()),
                )
            })
            .child(div().text_xs().child(
                rust_i18n::t!("update.version", version = env!("CARGO_PKG_VERSION")).to_string(),
            ))
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    fn update_settings(&self, _: &mut Context<Self>) -> impl IntoElement {
        self.version_info()
    }

    #[cfg(any(target_os = "linux", windows))]
    fn update_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let light = self.ui.store.settings.light;
        let (message, action) = match &self.ui.update {
            UpdateState::Unsupported => (String::new(), None),
            UpdateState::Idle => (
                String::new(),
                Some(rust_i18n::t!("update.check").to_string()),
            ),
            UpdateState::Checking => (rust_i18n::t!("update.checking").to_string(), None),
            UpdateState::Current => (
                rust_i18n::t!("update.current").to_string(),
                Some(rust_i18n::t!("update.check").to_string()),
            ),
            UpdateState::Available(release) => (
                rust_i18n::t!("update.available", version = release.version.to_string())
                    .to_string(),
                Some(rust_i18n::t!("update.install").to_string()),
            ),
            UpdateState::Installing => (rust_i18n::t!("update.installing").to_string(), None),
            UpdateState::Installed(_) => (
                rust_i18n::t!("update.installed").to_string(),
                Some(rust_i18n::t!("update.restart").to_string()),
            ),
            UpdateState::Failed => (
                rust_i18n::t!("update.failed").to_string(),
                Some(rust_i18n::t!("update.check").to_string()),
            ),
            UpdateState::RestartFailed(_) => (
                rust_i18n::t!("update.restart_failed").to_string(),
                Some(rust_i18n::t!("update.restart").to_string()),
            ),
        };
        self.version_info()
            .when(!matches!(self.ui.update, UpdateState::Unsupported), |el| {
                el.when(!message.is_empty(), |el| {
                    el.child(div().text_xs().child(message))
                })
                .children(action.map(|action| {
                    div()
                        .id("update-action")
                        .h(px(32.))
                        .px_3()
                        .flex()
                        .items_center()
                        .rounded_md()
                        .bg(rgb(if light { 0xdfe4e9 } else { 0x30343f }))
                        .cursor_pointer()
                        .child(action)
                        .on_click(cx.listener(move |s, _, window, cx| match &s.ui.update {
                            UpdateState::Idle | UpdateState::Current | UpdateState::Failed => {
                                s.check_update(UpdateCheck::Manual, window, cx)
                            }
                            UpdateState::Available(_) => s.install_update(window, cx),
                            UpdateState::Installed(_) | UpdateState::RestartFailed(_) => {
                                s.restart_updated(cx)
                            }
                            UpdateState::Unsupported
                            | UpdateState::Checking
                            | UpdateState::Installing => {}
                        }))
                }))
            })
    }

    fn settings_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let settings = &self.ui.store.settings;
        let defaults = settings.defaults;
        let light = settings.light;
        let on = |enabled| {
            if enabled {
                rust_i18n::t!("settings.on").to_string()
            } else {
                rust_i18n::t!("settings.off").to_string()
            }
        };
        let (title, rows): (_, Vec<(Setting, String, String, String)>) =
            match self.ui.settings_category {
                SettingsCategory::General => (
                    rust_i18n::t!("settings.general").to_string(),
                    vec![
                        (
                            Setting::Language,
                            rust_i18n::t!("settings.language").to_string(),
                            rust_i18n::t!("settings.language_description").to_string(),
                            settings.language.label(),
                        ),
                        (
                            Setting::RestoreBook,
                            rust_i18n::t!("settings.restore_book").to_string(),
                            rust_i18n::t!("settings.restore_book_description").to_string(),
                            on(settings.restore_book),
                        ),
                        (
                            Setting::RestoreWindow,
                            rust_i18n::t!("settings.restore_window").to_string(),
                            rust_i18n::t!("settings.restore_window_description").to_string(),
                            on(settings.restore_window),
                        ),
                        (
                            Setting::RestoreLibrary,
                            rust_i18n::t!("settings.restore_library").to_string(),
                            rust_i18n::t!("settings.restore_library_description").to_string(),
                            on(settings.restore_library),
                        ),
                    ],
                ),
                SettingsCategory::Appearance => (
                    rust_i18n::t!("settings.appearance").to_string(),
                    vec![
                        (
                            Setting::Theme,
                            rust_i18n::t!("settings.theme").to_string(),
                            rust_i18n::t!("settings.theme_description").to_string(),
                            if light {
                                rust_i18n::t!("settings.light").to_string()
                            } else {
                                rust_i18n::t!("settings.dark").to_string()
                            },
                        ),
                        (
                            Setting::Background,
                            rust_i18n::t!("settings.background").to_string(),
                            rust_i18n::t!("settings.background_description").to_string(),
                            if settings.white_background {
                                rust_i18n::t!("settings.white").to_string()
                            } else {
                                rust_i18n::t!("settings.black").to_string()
                            },
                        ),
                    ],
                ),
                SettingsCategory::Reading => (
                    rust_i18n::t!("settings.reading").to_string(),
                    vec![
                        (
                            Setting::Direction,
                            rust_i18n::t!("settings.direction").to_string(),
                            rust_i18n::t!("settings.direction_description").to_string(),
                            if defaults.rtl {
                                rust_i18n::t!("settings.rtl").to_string()
                            } else {
                                rust_i18n::t!("settings.ltr").to_string()
                            },
                        ),
                        (
                            Setting::Mode,
                            rust_i18n::t!("settings.mode").to_string(),
                            rust_i18n::t!("settings.mode_description").to_string(),
                            if defaults.spread {
                                rust_i18n::t!("settings.spread").to_string()
                            } else {
                                rust_i18n::t!("settings.single").to_string()
                            },
                        ),
                        (
                            Setting::Fit,
                            rust_i18n::t!("settings.fit").to_string(),
                            rust_i18n::t!("settings.fit_description").to_string(),
                            defaults.fit.label(),
                        ),
                        (
                            Setting::Cover,
                            rust_i18n::t!("reading.cover").to_string(),
                            rust_i18n::t!("settings.cover_description").to_string(),
                            on(defaults.layout.cover_alone),
                        ),
                        (
                            Setting::Landscape,
                            rust_i18n::t!("reading.landscape").to_string(),
                            rust_i18n::t!("settings.landscape_description").to_string(),
                            on(defaults.layout.landscape_alone),
                        ),
                        (
                            Setting::Split,
                            rust_i18n::t!("reading.split").to_string(),
                            rust_i18n::t!("settings.split_description").to_string(),
                            on(defaults.layout.split),
                        ),
                    ],
                ),
            };
        let categories = div()
            .id("settings-categories")
            .flex_none()
            .w(px(150.))
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .bg(rgb(if light { 0xe9ecf0 } else { SURFACE }))
            .children(
                [
                    (
                        SettingsCategory::General,
                        rust_i18n::t!("settings.general").to_string(),
                    ),
                    (
                        SettingsCategory::Appearance,
                        rust_i18n::t!("settings.appearance").to_string(),
                    ),
                    (
                        SettingsCategory::Reading,
                        rust_i18n::t!("settings.reading").to_string(),
                    ),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (category, label))| {
                    div()
                        .id(("settings-category", i))
                        .h(px(34.))
                        .px_3()
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .when(self.ui.settings_category == category, |el| {
                            el.bg(rgb(if light { 0xd4e5f5 } else { 0x384754 }))
                        })
                        .child(label)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.ui.settings_category = category;
                            cx.notify();
                        }))
                }),
            );
        let contents = div()
            .id("settings-content")
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(div().text_lg().child(title))
            .children(rows.into_iter().enumerate().map(
                |(i, (setting, label, description, value))| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .py_3()
                        .border_b_1()
                        .border_color(rgb(if light { 0xc2c7ce } else { 0x414449 }))
                        .child(div().text_sm().child(label))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(if light { 0x55606e } else { 0xa3a9b7 }))
                                .child(description),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .id(("setting-value", i))
                                        .min_w(px(100.))
                                        .h(px(32.))
                                        .px_3()
                                        .flex()
                                        .items_center()
                                        .rounded_md()
                                        .bg(rgb(if light { 0xdfe4e9 } else { 0x30343f }))
                                        .cursor_pointer()
                                        .child(value)
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.change_setting(setting, false, cx)
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("setting-reset", i))
                                        .text_xs()
                                        .cursor_pointer()
                                        .px_2()
                                        .child(rust_i18n::t!("settings.reset").to_string())
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.change_setting(setting, true, cx)
                                        })),
                                ),
                        )
                },
            ))
            .when(
                self.ui.settings_category == SettingsCategory::General,
                |el| el.child(self.update_settings(cx)),
            );
        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .child(categories)
            .child(contents)
            .into_any_element()
    }

    pub fn render_ui(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        title: String,
        message: Option<String>,
    ) -> AnyElement {
        let full = window.is_fullscreen();
        let radii = window_corner_radii(window, cx);
        let pages = self.pages.clone();
        let rtl = self.rtl;
        let zoom = self.zoom;
        let fit = self.fit_mode;
        let pan = self.pan;
        let window_state = crate::store::WindowState::capture(window);
        if self.ui.store.session.window != Some(window_state) {
            self.ui.store.session.window = Some(window_state);
            if self.ui.store.save_session().is_err() {
                tracing::error!(event = "window_state_save_failed");
            }
        }
        let previous_viewport = self.ui.viewport;
        let reader = cx.weak_entity();
        let page_canvas = gpui::canvas(
            move |bounds, window, _| {
                if previous_viewport != Some(bounds.size) {
                    window.on_next_frame(move |_, cx| {
                        let _ = reader.update(cx, |reader, cx| {
                            if reader.ui.viewport != Some(bounds.size) {
                                reader.ui.viewport = Some(bounds.size);
                                tracing::debug!(
                                    event = "ui_viewport",
                                    width = bounds.size.width.as_f32(),
                                    height = bounds.size.height.as_f32()
                                );
                                cx.notify();
                            }
                        });
                    });
                }
            },
            move |bounds, _, window, _| {
                for (page, image_bounds) in Self::page_layout(&pages, rtl, zoom, fit, pan, bounds) {
                    if window
                        .paint_image(
                            bounds,
                            image_bounds,
                            gpui::Corners::default(),
                            page.image.clone(),
                            0,
                            false,
                        )
                        .is_err()
                    {
                        tracing::error!(event = "page_paint_failed");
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
            .bg(rgb(if self.ui.store.settings.white_background {
                0xf5f5f5
            } else {
                0x202224
            }))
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
            .when(self.ui.settings && !full, |el| {
                el.rounded_bl(radii.bottom_left)
            })
            .bg(rgb(if self.ui.store.settings.light {
                0xe1e5e9
            } else {
                0x1c1e20
            }))
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .py_2()
            .children(
                [
                    (
                        Panel::Shelf,
                        "shelf",
                        "icons/folder.svg",
                        rust_i18n::t!("panel.shelf").to_string(),
                    ),
                    (
                        Panel::Pages,
                        "pages",
                        "icons/images.svg",
                        rust_i18n::t!("panel.pages").to_string(),
                    ),
                    (
                        Panel::History,
                        "history",
                        "icons/clock.svg",
                        rust_i18n::t!("panel.history").to_string(),
                    ),
                    (
                        Panel::Bookmarks,
                        "bookmarks",
                        "icons/bookmark.svg",
                        rust_i18n::t!("panel.bookmarks").to_string(),
                    ),
                ]
                .into_iter()
                .map(|(panel, id, path, label)| {
                    icon(
                        self.ui.store.settings.light,
                        id,
                        path,
                        label,
                        self.ui.panel == Some(panel),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| s.select_panel(panel, w, cx)))
                }),
            );
        let activity = activity.child(div().flex_1()).child(
            icon(
                self.ui.store.settings.light,
                "settings",
                "icons/settings.svg",
                if self.ui.update_available() {
                    rust_i18n::t!("update.notification").to_string()
                } else {
                    rust_i18n::t!("settings.title").to_string()
                },
                self.ui.settings,
            )
            .when(self.ui.show_update_badge(), |el| {
                el.relative().child(
                    div()
                        .absolute()
                        .top(px(3.))
                        .right(px(3.))
                        .size(px(8.))
                        .rounded_full()
                        .bg(rgb(0x4b96e8)),
                )
            })
            .on_click(cx.listener(|s, _, _, cx| {
                s.ui.settings = !s.ui.settings;
                if s.ui.settings && s.ui.show_update_badge() {
                    s.ui.settings_category = SettingsCategory::General;
                }
                cx.notify();
            })),
        );
        let panel = if full || self.ui.settings {
            None
        } else {
            self.ui.panel.map(|p| match p {
                Panel::Shelf => self.render_shelf(window, cx).into_any_element(),
                Panel::Pages => self.render_thumbnails(window, cx).into_any_element(),
                _ => self.saved_panel(p, window, cx),
            })
        };
        let top = self.top_bar(title, window, cx);
        let bottom = self.bottom_bar(&radii, cx);
        let display_bar = self.display_bar(cx);
        let colors = theme::current(cx);
        let root = div()
            .id("ui")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(Self::pointer))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| {
                    s.ui.resizing = false;
                    s.ui.slider_drag = false;
                }),
            )
            .on_drop(cx.listener(|s, paths: &ExternalPaths, w, cx| {
                if let Some(path) = paths.paths().first() {
                    tracing::debug!(event = "external_drop", count = paths.paths().len());
                    s.open(path.clone(), w, cx)
                }
            }))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .rounded_tl(radii.top_left)
            .rounded_tr(radii.top_right)
            .rounded_bl(radii.bottom_left)
            .rounded_br(radii.bottom_right)
            .bg(colors.background)
            .text_color(colors.foreground);
        if self.ui.settings && !full {
            root.child(top)
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h(px(0.))
                        .child(activity)
                        .child(self.settings_view(cx)),
                )
                .into_any_element()
        } else if full {
            root.when(self.ui.controls_visible, |el| el.child(top))
                .when(self.ui.controls_visible && self.ui.display_controls, |el| {
                    el.child(display_bar)
                })
                .child(viewer)
                .when(self.ui.controls_visible, |el| el.child(bottom))
                .when(self.ui.autoplay_menu, |el| {
                    el.child(self.autoplay_menu(window, cx))
                })
                .into_any_element()
        } else {
            root.child(top)
                .when(self.ui.display_controls, |el| el.child(display_bar))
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
                                            s.ui.resizing = true;
                                            cx.stop_propagation();
                                        }),
                                    ),
                            )
                        })
                        .child(viewer),
                )
                .child(bottom)
                .when(self.ui.autoplay_menu, |el| {
                    el.child(self.autoplay_menu(window, cx))
                })
                .into_any_element()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_list_marks_reading_and_completed_books_and_leaves_unread_blank() {
        assert_eq!(progress_marker(ReadingProgress::Unread), "");
        assert_eq!(progress_marker(ReadingProgress::Reading), "◐");
        assert_eq!(progress_marker(ReadingProgress::Completed), "✓");
    }
}
