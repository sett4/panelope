use super::{Reader, ReaderError, button};
use gpui::{
    Context, Entity, PathPromptOptions, ScrollStrategy, SharedString, Window, div, prelude::*, px,
    rgb, svg,
};
use gpui_kit::component::{
    list::ListItem,
    menu::PopupMenuItem,
    tree::{TreeEvent, TreeItem, TreeState, tree},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
enum BookKind {
    Archive,
    Pdf,
}

enum NodeKind {
    Directory { expanded: bool, scan: ScanState },
    Book(BookKind),
}

enum ScanState {
    Unloaded,
    Loading,
    Loaded(Vec<usize>),
    Failed,
}

struct Node {
    path: PathBuf,
    label: String,
    kind: NodeKind,
}

struct DirectoryContents {
    path: PathBuf,
    children: Vec<Node>,
    has_images: bool,
}

pub struct Bookshelf {
    pub tree: Entity<TreeState>,
    nodes: Vec<Node>,
    generation: u64,
    pending_reveal: Option<PathBuf>,
}

impl Bookshelf {
    pub fn new(cx: &mut Context<Reader>) -> Self {
        Self {
            tree: cx.new(|cx| TreeState::new(cx)),
            nodes: Vec::new(),
            generation: 0,
            pending_reveal: None,
        }
    }

    fn node_id(&self, index: usize) -> SharedString {
        format!("{}:{index}", self.generation).into()
    }

    fn index(&self, id: &str) -> Option<usize> {
        let (version, index) = id.split_once(':')?;
        let index = index.parse::<usize>().ok()?;
        (version.parse::<u64>().ok()? == self.generation && index < self.nodes.len())
            .then_some(index)
    }

    fn root(&self) -> Option<&Path> {
        self.nodes.first().map(|node| node.path.as_path())
    }

    fn reset(&mut self, path: PathBuf, cx: &mut Context<Reader>) -> SharedString {
        self.generation += 1;
        self.pending_reveal = None;
        self.nodes.clear();
        self.nodes.push(Node {
            label: file_label(&path),
            path,
            kind: NodeKind::Directory {
                expanded: true,
                scan: ScanState::Unloaded,
            },
        });
        self.rebuild(cx);
        self.node_id(0)
    }

    fn item(&self, index: usize) -> TreeItem {
        let node = &self.nodes[index];
        let label = match &node.kind {
            NodeKind::Directory {
                scan: ScanState::Loading,
                ..
            } => rust_i18n::t!("bookshelf.loading", name = node.label).to_string(),
            NodeKind::Directory {
                scan: ScanState::Failed,
                ..
            } => rust_i18n::t!("bookshelf.unavailable", name = node.label).to_string(),
            _ => node.label.clone(),
        };
        let item = TreeItem::new(self.node_id(index), label);
        match &node.kind {
            NodeKind::Directory { expanded, scan } => {
                let item = item.folder(true).expanded(*expanded);
                if let ScanState::Loaded(children) = scan {
                    item.children(children.iter().map(|&child| self.item(child)))
                } else {
                    item
                }
            }
            NodeKind::Book(_) => item,
        }
    }

    pub(crate) fn rebuild(&self, cx: &mut Context<Reader>) {
        let selected = self
            .tree
            .read(cx)
            .selected_item()
            .map(|item| item.id.clone());
        let roots: Vec<_> = (!self.nodes.is_empty())
            .then(|| self.item(0))
            .into_iter()
            .collect();
        self.tree.update(cx, |state, cx| {
            state.set_items(roots, cx);
            if let Some(id) = selected {
                let index = state.index_of(&id);
                state.set_selected_index(index, cx);
            }
        });
    }

    fn begin_load(&mut self, id: &SharedString) -> Option<PathBuf> {
        let index = self.index(id)?;
        let node = self.nodes.get_mut(index)?;
        let NodeKind::Directory { scan, .. } = &mut node.kind else {
            return None;
        };
        if !matches!(scan, ScanState::Unloaded | ScanState::Failed) {
            return None;
        }
        *scan = ScanState::Loading;
        Some(node.path.clone())
    }

    fn finish_load(
        &mut self,
        id: &SharedString,
        result: anyhow::Result<DirectoryContents>,
    ) -> Option<(PathBuf, bool)> {
        let index = self.index(id)?;
        let NodeKind::Directory {
            scan: ScanState::Loading,
            ..
        } = self.nodes[index].kind
        else {
            return None;
        };
        let state = match result {
            Ok(contents) => {
                self.nodes[index].path = contents.path;
                let start = self.nodes.len();
                self.nodes.extend(contents.children);
                let children = (start..self.nodes.len()).collect();
                let NodeKind::Directory { scan, .. } = &mut self.nodes[index].kind else {
                    unreachable!()
                };
                *scan = ScanState::Loaded(children);
                return Some((self.nodes[index].path.clone(), contents.has_images));
            }
            Err(error) => {
                tracing::warn!(
                    event = "bookshelf_scan_failed",
                    error_kind = crate::diagnostics::error_kind(&error)
                );
                ScanState::Failed
            }
        };
        if let NodeKind::Directory { scan, .. } = &mut self.nodes[index].kind {
            *scan = state;
        }
        None
    }

    fn id_for_path(&self, path: &Path) -> Option<SharedString> {
        self.nodes
            .iter()
            .position(|node| node.path == path)
            .map(|index| self.node_id(index))
    }

    // Reveal only while a newly opened book is pending. A manually collapsed
    // branch stays collapsed after that request has completed.
    fn reveal_step(&mut self, cx: &mut Context<Reader>) -> Option<SharedString> {
        let target = self.pending_reveal.clone()?;
        let mut deepest = None;
        for (index, node) in self.nodes.iter_mut().enumerate() {
            if target.starts_with(&node.path)
                && target != node.path
                && let NodeKind::Directory { expanded, .. } = &mut node.kind
            {
                *expanded = true;
                if deepest.is_none_or(|(_, depth)| node.path.components().count() > depth) {
                    deepest = Some((index, node.path.components().count()));
                }
            }
        }
        self.rebuild(cx);
        if let Some(id) = self.id_for_path(&target) {
            self.tree.update(cx, |state, cx| {
                if let Some(index) = state.index_of(&id) {
                    state.set_selected_index(Some(index), cx);
                    state.scroll_to_item(index, ScrollStrategy::Top);
                }
            });
            self.pending_reveal = None;
            return None;
        }
        if let Some((index, _)) = deepest {
            match &self.nodes[index].kind {
                NodeKind::Directory {
                    scan: ScanState::Unloaded,
                    ..
                } => return Some(self.node_id(index)),
                NodeKind::Directory {
                    scan: ScanState::Loading,
                    ..
                } => return None,
                _ => (),
            }
        }
        self.pending_reveal = None;
        None
    }
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

pub fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("/"))
            .join(path)
    }
}

pub fn default_root() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")))
}

fn scan_directory(path: &Path) -> anyhow::Result<DirectoryContents> {
    let path = path.canonicalize()?;
    let mut children = Vec::new();
    let mut has_images = false;
    for entry in fs::read_dir(&path)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?;
        let file = entry.path();
        let node_kind = if kind.is_dir() {
            NodeKind::Directory {
                expanded: false,
                scan: ScanState::Unloaded,
            }
        } else if kind.is_file() {
            if super::book::is_image(&file) {
                has_images = true;
            }
            let Some(extension) = file.extension().and_then(|extension| extension.to_str()) else {
                continue;
            };
            match extension.to_ascii_lowercase().as_str() {
                "zip" | "cbz" | "rar" | "cbr" | "7z" | "cb7" => NodeKind::Book(BookKind::Archive),
                "pdf" => NodeKind::Book(BookKind::Pdf),
                _ => continue,
            }
        } else {
            continue;
        }; // Do not follow symlinks, sockets or special files.
        children.push(Node {
            path: file,
            label: entry.file_name().to_string_lossy().into_owned(),
            kind: node_kind,
        });
    }
    children.sort_by(|a, b| {
        let a_folder = matches!(a.kind, NodeKind::Directory { .. });
        let b_folder = matches!(b.kind, NodeKind::Directory { .. });
        b_folder
            .cmp(&a_folder)
            .then_with(|| super::book::natural_cmp(&a.label, &b.label))
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(DirectoryContents {
        path,
        children,
        has_images,
    })
}

impl Reader {
    pub fn set_library_root(
        &mut self,
        path: PathBuf,
        auto_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = absolute(&path);
        if self.ui.store.session.library_root.as_ref() != Some(&path) {
            self.ui.store.session.library_root = Some(path.clone());
            if self.ui.store.save_session().is_err() {
                tracing::error!(event = "bookshelf_root_save_failed");
            }
        }
        self.show_library_root(path, auto_open, window, cx);
    }

    pub fn restore_library_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = if self.ui.store.settings.restore_library {
            self.ui
                .store
                .session
                .library_root
                .clone()
                .unwrap_or_else(default_root)
        } else {
            default_root()
        };
        self.show_library_root(absolute(&root), false, window, cx);
    }

    fn show_library_root(
        &mut self,
        path: PathBuf,
        auto_open: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self.bookshelf.reset(path, cx);
        self.load_tree_directory(id, auto_open, window, cx);
    }

    fn load_tree_directory(
        &mut self,
        id: SharedString,
        auto_open: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.bookshelf.begin_load(&id) else {
            return;
        };
        self.bookshelf.rebuild(cx);
        let epoch = self.book_epoch;
        let operation = crate::diagnostics::Operation::start("directory_scan", epoch, "folder");
        let task = cx
            .background_executor()
            .spawn(async move { (scan_directory(&path), operation) });
        cx.spawn_in(window, async move |reader, cx| {
            let (result, operation) = task.await;
            let _ = reader.update_in(cx, |reader, window, cx| {
                if reader.bookshelf.index(&id).is_none() {
                    operation.finish("discarded");
                    return;
                }
                let count = result
                    .as_ref()
                    .map_or(0, |contents| contents.children.len());
                let loaded = reader.bookshelf.finish_load(&id, result);
                tracing::debug!(
                    event = "tree_scan_done",
                    operation_id = operation.id,
                    book_epoch = epoch,
                    count,
                    elapsed_us = operation.elapsed_us()
                );
                operation.finish(if loaded.is_some() { "ok" } else { "error" });
                reader.bookshelf.rebuild(cx);
                if let Some((path, has_images)) = loaded
                    && auto_open
                    && reader.book_epoch == epoch
                    && has_images
                {
                    reader.open(path, window, cx);
                }
                if let Some(next) = reader.bookshelf.reveal_step(cx) {
                    reader.load_tree_directory(next, false, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn tree_event(&mut self, event: &TreeEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (id, expanded) = match event {
            TreeEvent::Expanded(id) => (id, true),
            TreeEvent::Collapsed(id) => (id, false),
        };
        let Some(index) = self.bookshelf.index(id) else {
            return;
        };
        if let NodeKind::Directory {
            expanded: state, ..
        } = &mut self.bookshelf.nodes[index].kind
        {
            *state = expanded;
        }
        if expanded {
            self.load_tree_directory(id.clone(), false, window, cx);
        }
    }

    pub fn reveal_book(
        &mut self,
        path: PathBuf,
        follow_outside_root: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.shelf_visible && self.bookshelf.root().is_none() {
            return;
        }
        if !self
            .bookshelf
            .root()
            .is_some_and(|root| path.starts_with(root))
        {
            if !follow_outside_root {
                return;
            }
            let root = path.parent().unwrap_or(&path).to_owned();
            self.set_library_root(root, false, window, cx);
        }
        self.bookshelf.pending_reveal = Some(path);
        if let Some(id) = self.bookshelf.reveal_step(cx) {
            self.load_tree_directory(id, false, window, cx);
        }
    }

    fn choose_library(&mut self, window: &Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(rust_i18n::t!("bookshelf.choose_root").to_string().into()),
        });
        cx.spawn_in(window, async move |reader, cx| {
            let result = picker.await;
            let _ = reader.update_in(cx, |reader, window, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        reader.set_library_root(path, false, window, cx);
                    }
                }
                Ok(Ok(None)) => (),
                Ok(Err(_)) => {
                    tracing::error!(event = "bookshelf_picker_failed");
                    reader.error = Some(ReaderError::Picker);
                    cx.notify();
                }
                Err(_) => {
                    tracing::error!(event = "bookshelf_picker_failed");
                    reader.error = Some(ReaderError::Picker);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn tree_activate(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.bookshelf.index(id) {
            let path = self.bookshelf.nodes[index].path.clone();
            if self.book.as_ref().is_none_or(|book| book.path != path) {
                self.open(path, window, cx);
            }
            window.focus(&self.focus, cx);
        }
    }

    pub fn tree_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        use gpui::Focusable;
        self.shelf_visible
            && self
                .bookshelf
                .tree
                .read(cx)
                .focus_handle(cx)
                .contains_focused(window, cx)
    }

    pub fn shelf_width(&self, window: &Window) -> f32 {
        if self.ui.showing(super::ui::Panel::Shelf, window) {
            self.ui.panel_width(window)
        } else {
            0.
        }
    }

    pub fn render_shelf(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let light = self.ui.store.settings.light;
        let active = self
            .book
            .as_ref()
            .and_then(|book| self.bookshelf.id_for_path(&book.path));
        let root = self
            .bookshelf
            .root()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let reader = cx.weak_entity();
        let menu_reader = reader.clone();
        let tree_state = self.bookshelf.tree.clone();
        let book_kinds: std::collections::HashMap<_, _> = self
            .bookshelf
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| match node.kind {
                NodeKind::Book(kind) => Some((self.bookshelf.node_id(index), kind)),
                _ => None,
            })
            .collect();
        let progress: std::collections::HashMap<_, _> = self
            .bookshelf
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| {
                (
                    self.bookshelf.node_id(index),
                    self.ui.store.progress(&node.path),
                )
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(self.shelf_width(window)))
            .h_full()
            .bg(rgb(if light { 0xf0f2f5 } else { 0x20232a }))
            .border_r_1()
            .border_color(rgb(if light { 0xc2c7ce } else { 0x343945 }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .p_2()
                    .child(
                        div()
                            .text_color(rgb(if light { 0x252b33 } else { 0xe5e7ec }))
                            .text_sm()
                            .child(rust_i18n::t!("panel.shelf").to_string()),
                    )
                    .child(
                        button("library-root", rust_i18n::t!("bookshelf.root").to_string())
                            .on_click(cx.listener(|s, _, w, cx| s.choose_library(w, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .pb_2()
                    .child(
                        super::ui::icon(
                            light,
                            "library-up",
                            "icons/arrow-up.svg",
                            rust_i18n::t!("bookshelf.up").to_string(),
                            false,
                        )
                        .size(px(24.))
                        .on_click(cx.listener(|s, _, w, cx| {
                            if let Some(parent) = s
                                .bookshelf
                                .root()
                                .and_then(Path::parent)
                                .map(Path::to_owned)
                            {
                                s.set_library_root(parent, false, w, cx);
                            }
                        })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_xs()
                            .text_color(rgb(if light { 0x55606e } else { 0xa3a9b7 }))
                            .child(root),
                    ),
            )
            .child(
                div().flex_1().min_h(px(0.)).overflow_hidden().child(
                    tree(&self.bookshelf.tree, move |_, entry, _, _, _| {
                        let id = entry.item().id.clone();
                        let is_folder = entry.is_folder();
                        let active = active.as_ref() == Some(&id);
                        let weak = reader.clone();
                        let state = tree_state.clone();
                        let icon = if is_folder {
                            if entry.is_expanded() {
                                "icons/folder-open.svg"
                            } else {
                                "icons/folder.svg"
                            }
                        } else if matches!(book_kinds.get(&id), Some(BookKind::Pdf)) {
                            "icons/file-text.svg"
                        } else {
                            "icons/archive.svg"
                        };
                        ListItem::new(id.clone())
                            .h(px(29.))
                            .px_2()
                            .py_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .w_full()
                                    .pl(px(entry.depth() as f32 * 13.))
                                    .child(div().flex_none().size(px(14.)).when(
                                        is_folder,
                                        |element| {
                                            element.child(
                                                svg()
                                                    .path(if entry.is_expanded() {
                                                        "icons/chevron-down.svg"
                                                    } else {
                                                        "icons/chevron-right.svg"
                                                    })
                                                    .size(px(14.))
                                                    .text_color(rgb(if light {
                                                        0x55606e
                                                    } else {
                                                        0xa3a9b7
                                                    })),
                                            )
                                        },
                                    ))
                                    .child(svg().path(icon).size(px(16.)).flex_none().text_color(
                                        if is_folder {
                                            rgb(0xd6b678)
                                        } else {
                                            rgb(0x9fb9df)
                                        },
                                    ))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w(px(0.))
                                            .truncate()
                                            .text_sm()
                                            .text_color(if active {
                                                rgb(if light { 0x176b52 } else { 0x84d5b6 })
                                            } else {
                                                rgb(if light { 0x252b33 } else { 0xdde2eb })
                                            })
                                            .child(entry.item().label.clone()),
                                    )
                                    .when(
                                        !is_folder
                                            || progress.get(&id).is_some_and(|p| {
                                                *p != crate::store::ReadingProgress::Unread
                                            }),
                                        |el| {
                                            el.child(
                                                div().text_xs().child(
                                                    progress
                                                        .get(&id)
                                                        .copied()
                                                        .unwrap_or_default()
                                                        .label(),
                                                ),
                                            )
                                        },
                                    )
                                    .when(active, |element| {
                                        element.child(
                                            div()
                                                .size(px(7.))
                                                .rounded_full()
                                                .flex_none()
                                                .bg(rgb(if light { 0x176b52 } else { 0x84d5b6 })),
                                        )
                                    }),
                            )
                            .on_click(move |event, window, cx| {
                                if !is_folder || event.click_count() == 2 {
                                    let _ = weak.update(cx, |reader, cx| {
                                        reader.tree_activate(&id, window, cx)
                                    });
                                } else {
                                    state.update(cx, |state, cx| state.focus(window, cx));
                                }
                            })
                    })
                    .context_menu(move |_, entry, menu, _, cx| {
                        let Some(reader) = menu_reader.upgrade() else {
                            return menu;
                        };
                        let shelf = &reader.read(cx).bookshelf;
                        let Some(index) = shelf.index(&entry.item().id) else {
                            return menu;
                        };
                        let node = &shelf.nodes[index];
                        if !matches!(node.kind, NodeKind::Book(_)) {
                            return menu;
                        }
                        let path = node.path.clone();
                        menu.item(
                            PopupMenuItem::new(rust_i18n::t!("bookshelf.reveal").to_string())
                                .on_click(move |_, _, cx| cx.reveal_path(&path)),
                        )
                    })
                    .size_full(),
                ),
            )
    }
}
