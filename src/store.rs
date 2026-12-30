use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fit {
    #[default]
    Whole,
    Width,
    Height,
    Original,
}

impl Fit {
    pub fn next(self) -> Self {
        match self {
            Self::Whole => Self::Width,
            Self::Width => Self::Height,
            Self::Height => Self::Original,
            Self::Original => Self::Whole,
        }
    }
    pub fn label(self) -> String {
        match self {
            Self::Whole => rust_i18n::t!("fit.whole").to_string(),
            Self::Width => rust_i18n::t!("fit.width").to_string(),
            Self::Height => rust_i18n::t!("fit.height").to_string(),
            Self::Original => rust_i18n::t!("fit.original").to_string(),
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingRecord {
    pub page: String,
    pub index: usize,
    pub occurrence: usize,
    pub rtl: bool,
    pub spread: bool,
    pub completed: bool,
    pub layout: crate::frame::Layout,
    pub spread_offsets: Vec<usize>,
    pub part: crate::frame::Part,
    pub fit: Fit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadingProgress {
    #[default]
    Unread,
    Reading,
    Completed,
}

impl ReadingProgress {
    pub fn label(self) -> String {
        match self {
            Self::Unread => rust_i18n::t!("progress.unread").to_string(),
            Self::Reading => rust_i18n::t!("progress.reading").to_string(),
            Self::Completed => rust_i18n::t!("progress.completed").to_string(),
        }
    }
}

pub struct Store {
    pub settings: Settings,
    pub library: Library,
    pub session: Session,
    paths: StorePaths,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: crate::i18n::Language,
    pub defaults: Defaults,
    pub restore_book: bool,
    pub restore_library: bool,
    pub restore_window: bool,
    pub light: bool,
    pub white_background: bool,
    pub autoplay_seconds: u64,
    pub diagnostics: serde_json::Value,
}

impl Settings {
    pub fn load() -> Self {
        load_json(StorePaths::resolve().settings.as_deref(), "settings")
    }

    pub fn autoplay_interval(&self) -> u64 {
        self.autoplay_seconds.clamp(1, 600)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: crate::i18n::Language::System,
            defaults: Defaults::default(),
            restore_book: false,
            restore_library: true,
            restore_window: false,
            light: false,
            white_background: false,
            autoplay_seconds: 15,
            diagnostics: serde_json::json!({}),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub history: Vec<PathBuf>,
    pub bookmarks: Vec<PathBuf>,
    pub records: BTreeMap<PathBuf, ReadingRecord>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub last_book: Option<PathBuf>,
    pub library_root: Option<PathBuf>,
    pub window: Option<WindowState>,
    pub last_update_check_unix_seconds: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    maximized: bool,
    fullscreen: bool,
}

impl WindowState {
    pub fn capture(window: &gpui::Window) -> Self {
        let state = window.window_bounds();
        let bounds = state.get_bounds();
        Self {
            x: bounds.origin.x.as_f32(),
            y: bounds.origin.y.as_f32(),
            width: bounds.size.width.as_f32(),
            height: bounds.size.height.as_f32(),
            maximized: matches!(state, gpui::WindowBounds::Maximized(_)),
            fullscreen: matches!(state, gpui::WindowBounds::Fullscreen(_)),
        }
    }

    pub fn bounds(self) -> gpui::WindowBounds {
        let bounds = gpui::Bounds::new(
            gpui::point(gpui::px(self.x), gpui::px(self.y)),
            gpui::size(
                gpui::px(self.width.max(560.)),
                gpui::px(self.height.max(380.)),
            ),
        );
        if self.fullscreen {
            gpui::WindowBounds::Fullscreen(bounds)
        } else if self.maximized {
            gpui::WindowBounds::Maximized(bounds)
        } else {
            gpui::WindowBounds::Windowed(bounds)
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Defaults {
    pub rtl: bool,
    pub spread: bool,
    pub layout: crate::frame::Layout,
    pub fit: Fit,
}

impl Default for Defaults {
    fn default() -> Self {
        Self {
            rtl: true,
            spread: false,
            layout: crate::frame::Layout::default(),
            fit: Fit::Whole,
        }
    }
}

struct StorePaths {
    settings: Option<PathBuf>,
    library: Option<PathBuf>,
    session: Option<PathBuf>,
}

#[cfg(not(windows))]
fn xdg_path(variable: &str, fallback: &str, filename: &str) -> Option<PathBuf> {
    let base = std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|home| home.join(fallback))
        })?;
    Some(base.join("panelope").join(filename))
}

#[cfg(windows)]
fn app_data(variable: &str, fallback: &str, filename: &str) -> Option<PathBuf> {
    let base = std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::home_dir().map(|home| home.join("AppData").join(fallback)))?;
    Some(base.join("Panelope").join(filename))
}

pub(crate) fn state_path(filename: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    return app_data("LOCALAPPDATA", "Local", filename);
    #[cfg(not(windows))]
    xdg_path("XDG_STATE_HOME", ".local/state", filename)
}

impl StorePaths {
    #[cfg(windows)]
    fn resolve() -> Self {
        Self {
            settings: app_data("APPDATA", "Roaming", "settings.json"),
            library: state_path("library.json"),
            session: state_path("session.json"),
        }
    }

    #[cfg(not(windows))]
    fn resolve() -> Self {
        Self {
            settings: xdg_path("XDG_CONFIG_HOME", ".config", "settings.json"),
            library: xdg_path("XDG_DATA_HOME", ".local/share", "library.json"),
            session: state_path("session.json"),
        }
    }
}

fn load_json<T: serde::de::DeserializeOwned + Default>(
    path: Option<&Path>,
    kind: &'static str,
) -> T {
    let Some(path) = path else {
        return T::default();
    };
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            report_load_failure(kind, "parse");
            T::default()
        }),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => T::default(),
        Err(_) => {
            report_load_failure(kind, "read");
            T::default()
        }
    }
}

fn report_load_failure(kind: &'static str, error_kind: &'static str) {
    if kind == "settings" {
        eprintln!("Cannot load application settings: {error_kind}");
    } else {
        tracing::warn!(event = "stored_data_load_failed", kind, error_kind);
    }
}

fn save_json(path: Option<&Path>, data: &impl Serialize) -> anyhow::Result<()> {
    let path = path.ok_or_else(|| anyhow::anyhow!("Missing home directory"))?;
    let bytes = serde_json::to_vec_pretty(data)?;
    let parent = path.parent().unwrap();
    fs::create_dir_all(parent)?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path)?;
    Ok(())
}

impl Store {
    pub fn load(settings: Settings) -> Self {
        Self::load_with_settings(StorePaths::resolve(), settings)
    }

    #[cfg(test)]
    fn load_from(paths: StorePaths) -> Self {
        let settings = load_json(paths.settings.as_deref(), "settings");
        Self::load_with_settings(paths, settings)
    }

    fn load_with_settings(paths: StorePaths, settings: Settings) -> Self {
        Self {
            settings,
            library: load_json(paths.library.as_deref(), "library"),
            session: load_json(paths.session.as_deref(), "session"),
            paths,
        }
    }

    pub fn save_settings(&self) -> anyhow::Result<()> {
        save_json(self.paths.settings.as_deref(), &self.settings)
    }

    pub fn save_library(&self) -> anyhow::Result<()> {
        save_json(self.paths.library.as_deref(), &self.library)
    }

    pub fn save_session(&self) -> anyhow::Result<()> {
        save_json(self.paths.session.as_deref(), &self.session)
    }

    pub fn progress(&self, path: &Path) -> ReadingProgress {
        match self.library.records.get(path) {
            Some(record) if record.completed => ReadingProgress::Completed,
            Some(_) => ReadingProgress::Reading,
            None => ReadingProgress::Unread,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn windows_paths_use_roaming_settings_and_local_state() {
        let paths = StorePaths::resolve();
        let roaming = PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("Panelope");
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Panelope");
        assert_eq!(paths.settings, Some(roaming.join("settings.json")));
        assert_eq!(paths.library, Some(local.join("library.json")));
        assert_eq!(paths.session, Some(local.join("session.json")));
        assert_eq!(state_path("logs"), Some(local.join("logs")));
        assert_eq!(
            crate::bookshelf::default_root(),
            std::env::home_dir().unwrap()
        );
    }

    #[test]
    fn language_preference_survives_settings_round_trip() {
        for language in [
            crate::i18n::Language::System,
            crate::i18n::Language::Japanese,
            crate::i18n::Language::English,
        ] {
            let settings = Settings {
                language,
                ..Settings::default()
            };
            let serialized = serde_json::to_string(&settings).unwrap();
            let loaded: Settings = serde_json::from_str(&serialized).unwrap();
            assert_eq!(language, loaded.language);
        }
    }

    #[test]
    fn existing_settings_enable_library_restore_by_default() {
        let settings: Settings = serde_json::from_str(r#"{"restore_book":true}"#).unwrap();
        assert!(settings.restore_library);
        assert!(settings.restore_book);
        assert_eq!(settings.autoplay_interval(), 15);
        assert_eq!(settings.language, crate::i18n::Language::System);
        assert_eq!(settings.diagnostics, serde_json::json!({}));
    }

    #[test]
    fn existing_session_without_update_check_time_starts_due() {
        let session: Session = serde_json::from_str(r#"{"last_book":"/example.cbz"}"#).unwrap();
        assert_eq!(session.last_book, Some(PathBuf::from("/example.cbz")));
        assert!(session.last_update_check_unix_seconds.is_none());
    }

    #[test]
    fn autoplay_interval_survives_settings_round_trip() {
        for (seconds, expected) in [(0, 1), (7, 7), (600, 600), (601, 600)] {
            let settings = Settings {
                autoplay_seconds: seconds,
                ..Settings::default()
            };
            let loaded: Settings =
                serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
            assert_eq!(loaded.autoplay_interval(), expected);
        }
    }

    #[test]
    fn json_files_are_independent_and_legacy_data_is_ignored() -> anyhow::Result<()> {
        let root = std::env::temp_dir().join(format!("panelope-store-test-{}", std::process::id()));
        let paths = || StorePaths {
            settings: Some(root.join("config/panelope/settings.json")),
            library: Some(root.join("data/panelope/library.json")),
            session: Some(root.join("state/panelope/session.json")),
        };
        let legacy = root.join("data/panelope/reading.json");
        fs::create_dir_all(legacy.parent().unwrap())?;
        fs::write(&legacy, r#"{"light":true,"history":["/old.cbz"]}"#)?;
        let result = (|| -> anyhow::Result<()> {
            let mut store = Store::load_from(paths());
            assert!(!store.settings.light);
            assert!(store.settings.restore_library);
            assert!(store.library.history.is_empty());
            assert!(store.session.last_book.is_none());
            assert!(store.session.library_root.is_none());
            assert!(store.session.last_update_check_unix_seconds.is_none());

            let book = PathBuf::from("/example.cbz");
            store.settings.light = true;
            store.settings.restore_book = true;
            store.settings.restore_library = false;
            store.save_settings()?;
            assert!(!paths().library.unwrap().exists());
            assert!(!paths().session.unwrap().exists());

            store.library.history.push(book.clone());
            store.library.bookmarks.push(book.clone());
            store.library.records.insert(
                book.clone(),
                ReadingRecord {
                    page: "page-10.jpg".into(),
                    index: 9,
                    spread_offsets: vec![1, 7],
                    completed: true,
                    ..ReadingRecord::default()
                },
            );
            store.save_library()?;
            assert!(!paths().session.unwrap().exists());

            store.session.last_book = Some(book.clone());
            store.session.library_root = Some(PathBuf::from("/comics"));
            store.session.last_update_check_unix_seconds = Some(123456);
            store.session.window = Some(WindowState {
                x: 30.,
                y: 50.,
                width: 800.,
                height: 600.,
                maximized: false,
                fullscreen: false,
            });
            store.save_session()?;

            let loaded = Store::load_from(paths());
            assert!(loaded.settings.light);
            assert!(loaded.settings.restore_book);
            assert!(!loaded.settings.restore_library);
            assert_eq!(loaded.library.history, vec![book.clone()]);
            assert_eq!(loaded.library.bookmarks, vec![book.clone()]);
            assert_eq!(loaded.library.records[&book].page, "page-10.jpg");
            assert_eq!(loaded.library.records[&book].spread_offsets, vec![1, 7]);
            assert_eq!(loaded.progress(&book), ReadingProgress::Completed);
            assert_eq!(loaded.session.last_book, Some(book));
            assert_eq!(loaded.session.library_root, Some(PathBuf::from("/comics")));
            assert_eq!(loaded.session.last_update_check_unix_seconds, Some(123456));
            assert_eq!(loaded.session.window.unwrap().width, 800.);
            assert_eq!(
                fs::read_to_string(&legacy)?,
                r#"{"light":true,"history":["/old.cbz"]}"#
            );

            fs::remove_file(paths().session.unwrap())?;
            let loaded = Store::load_from(paths());
            assert!(loaded.session.last_book.is_none());
            assert_eq!(loaded.library.history.len(), 1);
            assert!(loaded.settings.light);
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }
}
