use flate2::{Compression, write::GzEncoder};
use serde_json::{Map, Value, json};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
    time::{SystemTime, UNIX_EPOCH},
};
use tracing::{
    Event, Level, Metadata, Subscriber,
    field::{Field, Visit},
    span::{Attributes, Id, Record},
};

const DEFAULT_FILE_BYTES: u64 = 5 * 1024 * 1024;
const QUEUE_CAPACITY: usize = 1024;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub fn operation_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

fn unix_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros() as u64
}

fn session_id() -> String {
    let mut bytes = [0u8; 16];
    if getrandom::fill(&mut bytes).is_ok() {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    } else {
        format!("{:016x}{:016x}", unix_micros(), std::process::id())
    }
}

#[derive(Clone)]
struct Config {
    enabled: bool,
    level: Level,
    directory: Option<PathBuf>,
    max_file_bytes: u64,
    max_files: usize,
    compress_rotated: bool,
}

fn setting<T>(
    settings: &Value,
    key: &str,
    variable: &str,
    parse: impl Fn(&Value) -> Option<T>,
) -> Option<T> {
    resolve_setting(settings, key, variable, std::env::var_os(variable), parse)
}

fn resolve_setting<T>(
    settings: &Value,
    key: &str,
    variable: &str,
    environment: Option<std::ffi::OsString>,
    parse: impl Fn(&Value) -> Option<T>,
) -> Option<T> {
    if let Some(value) = environment {
        if let Some(value) = value
            .to_str()
            .and_then(|value| parse(&Value::String(value.into())))
        {
            return Some(value);
        }
        eprintln!("Invalid diagnostic environment setting: {variable}");
    }
    if let Some(value) = settings.get(key) {
        if let Some(value) = parse(value) {
            return Some(value);
        }
        eprintln!("Invalid diagnostic setting: {key}");
    }
    None
}

fn boolean(value: &Value) -> Option<bool> {
    value.as_bool().or_else(|| match value.as_str()? {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    })
}

fn positive(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str()?.parse().ok())
        .filter(|&n| n > 0)
}

impl Config {
    fn resolve(settings: &Value) -> Self {
        if !settings.is_object() && !settings.is_null() {
            eprintln!("Invalid diagnostics settings object");
        }
        let enabled = setting(settings, "enabled", "PANELOPE_TRACE", boolean).unwrap_or(false);
        let level = setting(settings, "level", "PANELOPE_LOG_LEVEL", |value| {
            value.as_str()?.parse().ok()
        })
        .unwrap_or(if enabled { Level::DEBUG } else { Level::WARN });
        let directory = setting(settings, "directory", "PANELOPE_LOG_DIR", |value| {
            let path = PathBuf::from(value.as_str()?);
            path.is_absolute().then_some(path)
        })
        .or_else(|| crate::store::state_path("logs"));
        Self {
            enabled,
            level,
            directory,
            max_file_bytes: setting(
                settings,
                "max_file_bytes",
                "PANELOPE_LOG_MAX_BYTES",
                positive,
            )
            .unwrap_or(DEFAULT_FILE_BYTES),
            max_files: setting(settings, "max_files", "PANELOPE_LOG_MAX_FILES", |value| {
                usize::try_from(positive(value)?).ok()
            })
            .unwrap_or(4),
            compress_rotated: setting(
                settings,
                "compress_rotated",
                "PANELOPE_LOG_COMPRESS",
                boolean,
            )
            .unwrap_or(true),
        }
    }
}

struct Fields(Map<String, Value>);

impl Visit for Fields {
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.0.insert(field.name().into(), json!(value));
    }
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.0.insert(field.name().into(), json!(value));
    }
    fn record_u128(&mut self, field: &Field, value: u128) {
        self.record_u64(field, value.min(u64::MAX as u128) as u64);
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        self.0.insert(field.name().into(), json!(value));
    }
    fn record_f64(&mut self, field: &Field, value: f64) {
        self.0.insert(field.name().into(), json!(value));
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.insert(field.name().into(), json!(value));
    }
    fn record_debug(&mut self, _: &Field, _: &dyn std::fmt::Debug) {}
}

enum Message {
    Event(Vec<u8>),
    Shutdown,
}

struct EventSubscriber {
    config: Config,
    session: String,
    sender: Option<SyncSender<Message>>,
    dropped: Arc<AtomicU64>,
}

impl Subscriber for EventSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.is_event()
            && (metadata.target() == "panelope" || metadata.target().starts_with("panelope::"))
            && *metadata.level() <= self.config.level
            && (self.config.enabled || *metadata.level() <= Level::WARN)
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(operation_id())
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        if !self.enabled(event.metadata()) {
            return;
        }
        let mut fields = Fields(Map::new());
        event.record(&mut fields);
        if !fields.0.contains_key("event") {
            return;
        }
        fields.0.insert("schema_version".into(), json!(1));
        fields.0.insert("timestamp_us".into(), json!(unix_micros()));
        fields
            .0
            .insert("level".into(), json!(event.metadata().level().as_str()));
        fields
            .0
            .insert("target".into(), json!(event.metadata().target()));
        fields.0.insert("session_id".into(), json!(self.session));
        let Ok(mut line) = serde_json::to_vec(&fields.0) else {
            return;
        };
        line.push(b'\n');
        if *event.metadata().level() <= Level::WARN {
            let _ = io::stderr().lock().write_all(&line);
        }
        if let Some(sender) = &self.sender
            && let Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) =
                sender.try_send(Message::Event(line))
        {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub struct Guard {
    sender: Option<SyncSender<Message>>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        tracing::info!(event = "shutdown");
        if let Some(sender) = self.sender.take() {
            let _ = sender.send(Message::Shutdown);
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct DependencyLogger;
static DEPENDENCY_LOGGER: DependencyLogger = DependencyLogger;

impl log::Log for DependencyLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Warn
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        // Dependency messages may contain file names or arbitrary error strings.
        let module = record.module_path().unwrap_or_default();
        let dependency = if module.starts_with("gpui_platform") {
            "gpui_platform"
        } else if module.starts_with("gpui") {
            "gpui"
        } else {
            "other"
        };
        match record.level() {
            log::Level::Error => tracing::error!(event = "dependency_error", dependency),
            log::Level::Warn => tracing::warn!(event = "dependency_warning", dependency),
            _ => {}
        }
    }

    fn flush(&self) {}
}

pub fn init(settings: &Value) -> Guard {
    let config = Config::resolve(settings);
    let session = session_id();
    let dropped = Arc::new(AtomicU64::new(0));
    let mut guard = Guard {
        sender: None,
        worker: None,
    };
    if config.enabled {
        let (sender, receiver) = mpsc::sync_channel(QUEUE_CAPACITY);
        let worker_config = config.clone();
        let worker_session = session.clone();
        let worker_dropped = dropped.clone();
        match thread::Builder::new()
            .name("panelope-diagnostics".into())
            .spawn(move || {
                let mut sink = RotatingLog::new(worker_config, worker_session);
                let mut pending_drops = 0;
                while let Ok(message) = receiver.recv() {
                    match message {
                        Message::Event(line) => {
                            let count = worker_dropped.swap(0, Ordering::Relaxed);
                            pending_drops += count;
                            if sink.write(&line).is_err() {
                                if pending_drops == 0 {
                                    eprintln!("Diagnostic writer unavailable; dropping records");
                                }
                                pending_drops += 1;
                            } else if pending_drops != 0 && sink.report_drops(pending_drops).is_ok()
                            {
                                pending_drops = 0;
                            }
                        }
                        Message::Shutdown => break,
                    }
                }
                pending_drops += worker_dropped.swap(0, Ordering::Relaxed);
                if pending_drops != 0 && sink.report_drops(pending_drops).is_err() {
                    eprintln!("Diagnostic records dropped: {pending_drops}");
                }
                if sink.finish().is_err() {
                    eprintln!("Diagnostic log shutdown failed");
                }
            }) {
            Ok(worker) => {
                guard.worker = Some(worker);
                guard.sender = Some(sender);
            }
            Err(_) => eprintln!("Diagnostic writer unavailable"),
        }
    }
    let subscriber = EventSubscriber {
        config,
        session,
        sender: guard.sender.clone(),
        dropped,
    };
    if tracing::subscriber::set_global_default(subscriber).is_err() {
        eprintln!("Diagnostic subscriber unavailable");
    }
    if log::set_logger(&DEPENDENCY_LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    tracing::info!(event = "startup", version = env!("CARGO_PKG_VERSION"));
    guard
}

fn private_file(path: &Path, exclusive: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    options.mode(0o600);
    options
        .read(true)
        .write(true)
        .create(true)
        .create_new(exclusive)
        .truncate(false)
        .open(path)
}

struct ActiveFile {
    file: File,
    path: PathBuf,
    bytes: u64,
}

struct RotatingLog {
    config: Config,
    session: String,
    active: Option<ActiveFile>,
}

impl RotatingLog {
    fn new(config: Config, session: String) -> Self {
        Self {
            config,
            session,
            active: None,
        }
    }

    fn report_drops(&mut self, count: u64) -> io::Result<()> {
        let mut line = serde_json::to_vec(&json!({
            "schema_version": 1, "timestamp_us": unix_micros(), "level": "WARN",
            "target": "panelope::diagnostics", "session_id": self.session,
            "event": "records_dropped", "count": count
        }))?;
        line.push(b'\n');
        self.write(&line)?;
        eprintln!("Diagnostic records dropped: {count}");
        Ok(())
    }

    fn write(&mut self, line: &[u8]) -> io::Result<()> {
        let directory = self
            .config
            .directory
            .clone()
            .ok_or(io::ErrorKind::NotFound)?;
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        builder.mode(0o700);
        builder.recursive(true).create(&directory)?;
        let lock = private_file(&directory.join(".panelope.lock"), false)?;
        lock.lock()?;
        if line.len() as u64 > self.config.max_file_bytes {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "diagnostic record exceeds limit",
            ));
        }
        if self
            .active
            .as_ref()
            .is_some_and(|active| active.bytes + line.len() as u64 > self.config.max_file_bytes)
        {
            self.close_active()?;
        }
        if self.active.is_none() {
            self.make_room_locked(&directory)?;
            let path = directory.join(format!(
                "panelope-{:020}-{}-{}.jsonl",
                unix_micros(),
                self.session,
                operation_id()
            ));
            let file = private_file(&path, true)?;
            file.lock()?;
            self.active = Some(ActiveFile {
                file,
                path,
                bytes: 0,
            });
        }
        let active = self.active.as_mut().unwrap();
        if let Err(error) = active.file.write_all(line) {
            // Recover from partial writes without preserving a malformed JSON record.
            let _ = active.file.set_len(active.bytes);
            self.active = None;
            return Err(error);
        }
        active.bytes += line.len() as u64;
        Ok(())
    }

    fn close_active(&mut self) -> io::Result<()> {
        let Some(active) = self.active.take() else {
            return Ok(());
        };
        active.file.sync_all()?;
        drop(active.file);
        if self.config.compress_rotated && compress(&active.path).is_err() {
            eprintln!("Diagnostic compression failed");
        }
        Ok(())
    }

    fn finish(&mut self) -> io::Result<()> {
        if self.active.is_none() {
            return Ok(());
        }
        let directory = self
            .config
            .directory
            .as_ref()
            .ok_or(io::ErrorKind::NotFound)?;
        let lock = private_file(&directory.join(".panelope.lock"), false)?;
        lock.lock()?;
        self.close_active()
    }

    fn make_room_locked(&self, directory: &Path) -> io::Result<()> {
        let mut logs = Vec::new();
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !is_log_name(name) {
                continue;
            }
            if name.ends_with(".jsonl.gz.tmp") {
                fs::remove_file(entry.path())?;
            } else if name.ends_with(".jsonl") || name.ends_with(".jsonl.gz") {
                logs.push(entry.path());
            }
        }
        logs.sort();
        let mut count = logs.len();
        for path in logs {
            if count < self.config.max_files {
                break;
            }
            let file = OpenOptions::new().read(true).write(true).open(&path)?;
            match file.try_lock() {
                Ok(()) => {
                    fs::remove_file(path)?;
                    count -= 1;
                }
                Err(fs::TryLockError::WouldBlock) => {}
                Err(fs::TryLockError::Error(error)) => return Err(error),
            }
        }
        if count >= self.config.max_files {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "diagnostic capacity occupied",
            ));
        }
        Ok(())
    }
}

pub(crate) fn is_log_name(name: &str) -> bool {
    let Some(stem) = name.strip_prefix("panelope-").and_then(|name| {
        name.strip_suffix(".jsonl.gz.tmp")
            .or_else(|| name.strip_suffix(".jsonl.gz"))
            .or_else(|| name.strip_suffix(".jsonl"))
    }) else {
        return false;
    };
    let mut parts = stem.split('-');
    matches!((parts.next(), parts.next(), parts.next(), parts.next()),
        (Some(timestamp), Some(session), Some(sequence), None)
        if timestamp.len() == 20 && timestamp.bytes().all(|b| b.is_ascii_digit())
            && session.len() == 32 && session.bytes().all(|b| b.is_ascii_hexdigit())
            && sequence.parse::<u64>().is_ok())
}

pub(crate) fn configured_directory(settings: &Value) -> Option<PathBuf> {
    Config::resolve(settings).directory
}

fn compress(path: &Path) -> io::Result<()> {
    let output = path.with_extension("jsonl.gz");
    let temporary = path.with_extension("jsonl.gz.tmp");
    let mut source = File::open(path)?;
    let target = private_file(&temporary, true)?;
    let result = (|| {
        let mut encoder = GzEncoder::new(target, Compression::default());
        io::copy(&mut source, &mut encoder)?;
        encoder.finish()?.sync_all()?;
        if output.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "compressed log already exists",
            ));
        }
        fs::rename(&temporary, &output)?;
        if let Err(error) = fs::remove_file(path) {
            let _ = fs::remove_file(&output);
            return Err(error);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

pub struct Operation {
    pub id: u64,
    kind: &'static str,
    epoch: u64,
    format: &'static str,
    started: std::time::Instant,
    finished: bool,
}

impl Operation {
    pub fn start(kind: &'static str, epoch: u64, format: &'static str) -> Self {
        let operation = Self {
            id: operation_id(),
            kind,
            epoch,
            format,
            started: std::time::Instant::now(),
            finished: false,
        };
        tracing::debug!(
            event = "operation_start",
            operation_id = operation.id,
            kind,
            book_epoch = epoch,
            input_format = format
        );
        operation
    }

    pub fn elapsed_us(&self) -> u64 {
        self.started.elapsed().as_micros() as u64
    }

    pub fn finish(mut self, outcome: &'static str) {
        self.record(outcome);
        self.finished = true;
    }

    fn record(&self, outcome: &'static str) {
        tracing::debug!(
            event = "operation_end",
            operation_id = self.id,
            kind = self.kind,
            book_epoch = self.epoch,
            input_format = self.format,
            outcome,
            elapsed_us = self.elapsed_us()
        );
    }
}

impl Drop for Operation {
    fn drop(&mut self) {
        if !self.finished {
            self.record("canceled");
        }
    }
}

pub fn error_kind(error: &anyhow::Error) -> &'static str {
    for cause in error.chain() {
        if let Some(error) = cause.downcast_ref::<io::Error>() {
            return match error.kind() {
                io::ErrorKind::NotFound => "not_found",
                io::ErrorKind::PermissionDenied => "permission_denied",
                io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => "invalid_data",
                io::ErrorKind::StorageFull => "storage_full",
                _ => "io",
            };
        }
        if let Some(error) = cause.downcast_ref::<image::ImageError>() {
            return match error {
                image::ImageError::Decoding(_) => "invalid_image",
                image::ImageError::Unsupported(_) => "unsupported_image",
                image::ImageError::Limits(_) => "image_limits",
                _ => "image",
            };
        }
        if let Some(error) = cause.downcast_ref::<zip::result::ZipError>() {
            return match error {
                zip::result::ZipError::InvalidArchive(_) => "invalid_archive",
                zip::result::ZipError::UnsupportedArchive(_) => "unsupported_archive",
                zip::result::ZipError::InvalidPassword => "invalid_password",
                zip::result::ZipError::FileNotFound => "entry_not_found",
                _ => "archive",
            };
        }
    }
    "other"
}

pub fn input_format(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("zip" | "cbz") => "zip",
        Some("rar" | "cbr") => "rar",
        Some("7z" | "cb7") => "7z",
        Some("pdf") => "pdf",
        _ => "folder",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use std::io::Read;

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("panelope-diagnostics-test-{}", session_id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn config(directory: &TestDirectory, max_files: usize) -> Config {
        Config {
            enabled: true,
            level: Level::DEBUG,
            directory: Some(directory.0.clone()),
            max_file_bytes: 8,
            max_files,
            compress_rotated: true,
        }
    }

    fn logs(directory: &TestDirectory) -> Vec<PathBuf> {
        let mut result: Vec<_> = fs::read_dir(&directory.0)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(is_log_name)
            })
            .collect();
        result.sort();
        result
    }

    #[test]
    fn settings_override_independently_and_invalid_values_fall_back() {
        let settings = json!({"enabled": true, "max_files": 7, "compress_rotated": false});
        assert_eq!(
            resolve_setting(&settings, "max_files", "TEST", Some("2".into()), positive),
            Some(2)
        );
        assert_eq!(
            resolve_setting(&settings, "max_files", "TEST", Some("0".into()), positive),
            Some(7)
        );
        assert_eq!(
            resolve_setting(&settings, "enabled", "TEST", Some("0".into()), boolean),
            Some(false)
        );
        assert_eq!(
            resolve_setting(&settings, "compress_rotated", "TEST", None, boolean),
            Some(false)
        );
        assert_eq!(settings["enabled"], true);
        assert_eq!(settings["max_files"], 7);
    }

    #[test]
    fn rotation_compresses_closed_files_and_removes_oldest() -> io::Result<()> {
        let directory = TestDirectory::new();
        let mut writer = RotatingLog::new(config(&directory, 2), session_id());
        writer.write(b"first\n")?;
        writer.write(b"second\n")?;
        let paths = logs(&directory);
        assert_eq!(paths.len(), 2);
        assert!(paths[0].extension().is_some_and(|ext| ext == "gz"));
        let mut decoded = String::new();
        GzDecoder::new(File::open(&paths[0])?).read_to_string(&mut decoded)?;
        assert_eq!(decoded, "first\n");
        writer.write(b"third\n")?;
        let paths = logs(&directory);
        assert_eq!(paths.len(), 2);
        let mut decoded = String::new();
        GzDecoder::new(File::open(&paths[0])?).read_to_string(&mut decoded)?;
        assert_eq!(decoded, "second\n");
        // Windows locks prevent reading an active log through a second handle.
        drop(writer);
        assert_eq!(fs::read(&paths[1])?, b"third\n");
        #[cfg(unix)]
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&fs::metadata(&paths[1])?.permissions())
                & 0o777,
            0o600
        );
        Ok(())
    }

    #[test]
    fn shared_limit_preserves_active_log_and_unrelated_files() -> io::Result<()> {
        let directory = TestDirectory::new();
        let unrelated = directory.0.join("panelope-other.jsonl");
        fs::write(&unrelated, "unrelated")?;
        let mut first = RotatingLog::new(config(&directory, 1), session_id());
        let mut second = RotatingLog::new(config(&directory, 1), session_id());
        first.write(b"first\n")?;
        assert!(second.write(b"second\n").is_err());
        drop(first);
        assert_eq!(fs::read(&logs(&directory)[0])?, b"first\n");
        second.write(b"second\n")?;
        drop(second);
        assert_eq!(fs::read(&logs(&directory)[0])?, b"second\n");
        assert_eq!(fs::read_to_string(unrelated)?, "unrelated");
        Ok(())
    }

    #[test]
    fn compression_failure_keeps_source_and_disabled_compression_keeps_plain_logs() -> io::Result<()>
    {
        let directory = TestDirectory::new();
        let source = directory.0.join("test.jsonl");
        fs::write(&source, "original")?;
        fs::write(source.with_extension("jsonl.gz"), "existing")?;
        assert!(compress(&source).is_err());
        assert_eq!(fs::read_to_string(&source)?, "original");
        assert!(!source.with_extension("jsonl.gz.tmp").exists());

        let mut settings = config(&directory, 2);
        settings.compress_rotated = false;
        let mut writer = RotatingLog::new(settings, session_id());
        writer.write(b"first\n")?;
        writer.write(b"second\n")?;
        let paths = logs(&directory);
        assert_eq!(paths.len(), 2);
        assert!(
            paths
                .iter()
                .all(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        );
        Ok(())
    }

    #[test]
    fn structured_event_filters_dependency_messages_and_debug_values() {
        let directory = TestDirectory::new();
        let (sender, receiver) = mpsc::sync_channel(8);
        let subscriber = EventSubscriber {
            config: config(&directory, 2),
            session: session_id(),
            sender: Some(sender),
            dropped: Arc::new(AtomicU64::new(0)),
        };
        tracing::subscriber::with_default(subscriber, || {
            tracing::debug!(target: "dependency", event = "raw", path = "/private/book.cbz");
            tracing::debug!(target: "panelope", event = "request", hit = true, elapsed_us = 42_u64,
                raw_error = ?"/private/book.cbz");
        });
        let Message::Event(line) = receiver.try_recv().unwrap() else {
            panic!("missing event");
        };
        let value: Value = serde_json::from_slice(&line).unwrap();
        assert_eq!(value["event"], "request");
        assert_eq!(value["hit"], true);
        assert_eq!(value["elapsed_us"], 42);
        assert_eq!(value["schema_version"], 1);
        assert!(value.get("raw_error").is_none());
        assert!(!String::from_utf8_lossy(&line).contains("/private/"));
        assert!(receiver.try_recv().is_err());
    }
}
