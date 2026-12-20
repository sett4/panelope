use super::{
    Reader,
    cache::{LoadedPage, PageKey},
};
use gpui::{
    App, Context, ScrollStrategy, UniformListScrollHandle, Window, div, img, prelude::*, px, rgb,
    uniform_list,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    ops::Range,
    rc::Rc,
    time::Instant,
};

const EDGE: u32 = 128;
const CACHE_ITEMS: usize = 64;
const COLUMNS: usize = 2;

#[derive(Default)]
pub struct Thumbnails {
    pub visible: bool,
    rows: Range<usize>,
    scroll: UniformListScrollHandle,
    images: HashMap<usize, LoadedPage>,
    age: VecDeque<usize>,
    failed: HashSet<usize>,
}

impl Thumbnails {
    pub fn reset(&mut self, window: &mut Window) {
        for (_, page) in self.images.drain() {
            let _ = window.drop_image(page.image);
        }
        self.age.clear();
        self.failed.clear();
        self.rows = 0..0;
        self.scroll = UniformListScrollHandle::new();
    }

    fn visible_pages(&self, len: usize) -> Range<usize> {
        self.rows.start * COLUMNS..(self.rows.end * COLUMNS).min(len)
    }

    pub fn reveal(&self, page: usize) {
        if self.visible {
            self.scroll
                .scroll_to_item(page / COLUMNS, ScrollStrategy::Nearest);
        }
    }

    fn insert(&mut self, page: LoadedPage, window: &mut Window, len: usize) {
        if self.images.len() >= CACHE_ITEMS {
            let visible = self.visible_pages(len);
            if let Some(position) = self.age.iter().position(|index| !visible.contains(index)) {
                let index = self.age.remove(position).unwrap();
                if let Some(old) = self.images.remove(&index) {
                    let _ = window.drop_image(old.image);
                }
            } else {
                return;
            }
        }
        self.age.push_back(page.key.index);
        self.images.insert(page.key.index, page);
    }

    fn bytes(&self) -> usize {
        self.images
            .values()
            .map(|p| p.width as usize * p.height as usize * 4)
            .sum()
    }
}

impl Reader {
    pub fn thumbnail_width(&self, window: &Window) -> f32 {
        if self.ui.showing(super::ui::Panel::Pages, window) {
            self.ui.panel_width(window)
        } else {
            0.
        }
    }

    pub fn toggle_thumbnails(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.thumbnails.visible = !self.thumbnails.visible;
        self.thumbnails.rows = 0..0;
        if self.thumbnails.visible {
            self.thumbnails
                .scroll
                .scroll_to_item(self.cursor / COLUMNS, ScrollStrategy::Nearest);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn select_thumbnail(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let next = self.frame_start(index);
        self.forward = next >= self.cursor;
        self.select_page(next);
        window.focus(&self.focus, cx);
        self.request_frame(window, cx);
    }

    pub fn start_thumbnail_decode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.decoding || !self.thumbnails.visible {
            return;
        }
        let Some(book) = self.book.clone() else {
            return;
        };
        let visible = self.thumbnails.visible_pages(book.len());
        if self.thumbnails.images.len() >= CACHE_ITEMS
            && self
                .thumbnails
                .images
                .keys()
                .all(|index| visible.contains(index))
        {
            return;
        }
        let Some(index) = visible
            .filter(|index| {
                !self.thumbnails.images.contains_key(index)
                    && !self.thumbnails.failed.contains(index)
            })
            .min_by_key(|index| index.abs_diff(self.cursor))
        else {
            return;
        };

        let epoch = self.book_epoch;
        let key = PageKey {
            part: crate::frame::Part::Whole,
            index,
            edge: Some(EDGE),
        };
        self.decoding = true;
        if self.trace {
            eprintln!("thumb_start epoch={epoch} page={}", index + 1);
        }
        let task = cx.background_executor().spawn(async move {
            let start = Instant::now();
            (LoadedPage::decode(&book, key), start.elapsed())
        });
        cx.spawn_in(window, async move |this, cx| {
            let (result, elapsed) = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.decoding = false;
                let len = this.book.as_ref().map_or(0, |book| book.len());
                if this.book_epoch == epoch && this.thumbnails.visible && this.thumbnails.visible_pages(len).contains(&index) {
                    match result {
                        Ok(page) => {
                            let dimensions = (page.width, page.height);
                            this.thumbnails.insert(page, window, len);
                            if this.trace {
                                eprintln!("thumb_ready epoch={epoch} page={} elapsed_us={} width={} height={} entries={} bytes={}", index + 1, elapsed.as_micros(), dimensions.0, dimensions.1, this.thumbnails.images.len(), this.thumbnails.bytes());
                            }
                        }
                        Err(error) => {
                            this.thumbnails.failed.insert(index);
                            eprintln!("thumb_error page={} error={error:#}", index + 1);
                        }
                    }
                } else if this.trace {
                    eprintln!("thumb_discard epoch={epoch} page={}", index + 1);
                }
                // Recheck full-sized pages before starting another thumbnail.
                this.start_decode(window, cx);
                cx.notify();
            });
        }).detach();
    }

    pub fn render_thumbnails(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.book.as_ref().map_or(0, |book| book.len());
        let light = self.ui.store.settings.light;
        let width = self.thumbnail_width(window);
        let epoch = self.book_epoch;
        let entity = cx.weak_entity();
        // A uniform_list calls its render function once to measure a row and
        // again for its actual viewport. Publish only the last range per paint.
        let pending = Rc::new(RefCell::new(None::<Range<usize>>));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(width))
            .h_full()
            .bg(rgb(if light { 0xf0f2f5 } else { 0x20232a }))
            .border_l_1()
            .border_color(rgb(if light { 0xc2c7ce } else { 0x343945 }))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .px_2()
                    .py_2()
                    .text_sm()
                    .child(rust_i18n::t!("panel.pages").to_string())
                    .child(format!("{count}")),
            )
            .child(
                div().min_h(px(0.)).flex_1().overflow_hidden().child(
                    uniform_list(
                        "page-thumbnails",
                        count.div_ceil(COLUMNS),
                        cx.processor(
                            move |reader,
                                  range: Range<usize>,
                                  window: &mut Window,
                                  cx: &mut Context<Reader>| {
                                if pending.borrow_mut().replace(range.clone()).is_none() {
                                    let pending = pending.clone();
                                    let entity = entity.clone();
                                    window.defer(cx, move |window, cx: &mut App| {
                                        let Some(rows) = pending.borrow_mut().take() else {
                                            return;
                                        };
                                        let _ = entity.update(cx, |reader, cx| {
                                            if reader.book_epoch != epoch
                                                || !reader.thumbnails.visible
                                                || reader.thumbnails.rows == rows
                                            {
                                                return;
                                            }
                                            reader.thumbnails.rows = rows;
                                            if reader.trace {
                                                eprintln!(
                                                    "thumb_range epoch={epoch} pages={:?}",
                                                    reader.thumbnails.visible_pages(count)
                                                );
                                            }
                                            reader.start_decode(window, cx);
                                        });
                                    });
                                }
                                range
                                    .map(|row| {
                                        let mut element =
                                            div().h(px(150.)).w_full().flex().gap_1().px_1().py_1();
                                        for index in row * COLUMNS..((row + 1) * COLUMNS).min(count)
                                        {
                                            let selected = index >= reader.cursor
                                                && index < reader.cursor + reader.frame_count();
                                            let page = reader.thumbnails.images.get(&index);
                                            let label = if reader.thumbnails.failed.contains(&index)
                                            {
                                                rust_i18n::t!("reader.unavailable").to_string()
                                            } else {
                                                "…".to_string()
                                            };
                                            element = element.child(
                                                div()
                                                    .id(index)
                                                    .flex_1()
                                                    .min_w(px(0.))
                                                    .flex()
                                                    .flex_col()
                                                    .items_center()
                                                    .justify_between()
                                                    .rounded_sm()
                                                    .bg(if selected {
                                                        rgb(if light { 0xc5def5 } else { 0x344866 })
                                                    } else {
                                                        rgb(if light { 0xdfe4e9 } else { 0x2a2e36 })
                                                    })
                                                    .border_1()
                                                    .border_color(if selected {
                                                        rgb(0x6dd6b1)
                                                    } else {
                                                        rgb(if light { 0xc2c7ce } else { 0x343945 })
                                                    })
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(
                                                        move |reader, _, window, cx| {
                                                            reader
                                                                .select_thumbnail(index, window, cx)
                                                        },
                                                    ))
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .w_full()
                                                            .min_h(px(0.))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .overflow_hidden()
                                                            .when_some(page, |d, page| {
                                                                let scale = ((width / 2. - 12.)
                                                                    / page.width as f32)
                                                                    .min(120. / page.height as f32)
                                                                    .min(1.);
                                                                d.child(
                                                                    img(page.image.clone())
                                                                        .w(px(page.width as f32
                                                                            * scale))
                                                                        .h(px(page.height as f32
                                                                            * scale)),
                                                                )
                                                            })
                                                            .when(page.is_none(), |d| {
                                                                d.child(label)
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(if light {
                                                                0x252b33
                                                            } else {
                                                                0xe5e7ec
                                                            }))
                                                            .child(format!("{}", index + 1)),
                                                    ),
                                            );
                                        }
                                        element
                                    })
                                    .collect()
                            },
                        ),
                    )
                    .track_scroll(&self.thumbnails.scroll)
                    .size_full(),
                ),
            )
    }
}
