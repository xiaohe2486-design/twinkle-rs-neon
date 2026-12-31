//! Lightweight `tracing` file logger with bounded startup truncation.
//!
//! Writes structured lines to `%APPDATA%\twinkle-rs\twinkle-rs.log` without
//! pulling in the heavier `tracing-subscriber` + `tracing-appender` stack.

use chrono::Local;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

use crate::store;

/// Maximum log size allowed at startup before truncation (512 KiB).
pub const MAX_LOG_BYTES: u64 = 512 * 1024;
/// Number of trailing bytes preserved when truncating (128 KiB).
pub const TRIM_KEEP_BYTES: usize = 128 * 1024;

static GLOBAL_LOG_FILE: OnceLock<Mutex<File>> = OnceLock::new();

/// Resolves `%APPDATA%\twinkle-rs\twinkle-rs.log` (sibling of `config.json`).
pub fn log_path() -> PathBuf {
    let mut path = store::config_path();
    path.set_file_name("twinkle-rs.log");
    path
}

/// If `path` exceeds `max_bytes`, retains the trailing `keep_bytes` aligned to the
/// next newline boundary and prepends a truncation banner.
pub fn trim_log_if_needed(path: &Path, max_bytes: u64, keep_bytes: usize) {
    let Ok(meta) = fs::metadata(path) else {
        return;
    };
    if meta.len() <= max_bytes {
        return;
    }

    let Ok(content) = fs::read(path) else {
        return;
    };
    let tail_start = content.len().saturating_sub(keep_bytes);
    let aligned_start = content[tail_start..]
        .iter()
        .position(|&b| b == b'\n')
        .map(|offset| tail_start + offset + 1)
        .unwrap_or(tail_start);

    let mut out = Vec::with_capacity(32 + content.len().saturating_sub(aligned_start));
    out.extend_from_slice(b"--- log truncated ---\n");
    out.extend_from_slice(&content[aligned_start..]);
    let _ = fs::write(path, out);
}

fn format_line(level: &str, target: &str, msg: &str) -> String {
    let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
    format!("[{ts}] [{level}] [{target}] {msg}\n")
}

/// Appends a raw line directly to the log file (safe to use inside panic hooks).
pub fn append_raw_line(level: &str, target: &str, msg: &str) {
    let line = format_line(level, target, msg);
    if let Some(mutex) = GLOBAL_LOG_FILE.get() {
        if let Ok(mut file) = mutex.lock() {
            let _ = file.write_all(line.as_bytes());
            let _ = file.flush();
            return;
        }
    }

    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(line.as_bytes());
        let _ = file.flush();
    }
}

struct MessageVisitor {
    message: String,
    extras: Vec<String>,
}

impl MessageVisitor {
    fn new() -> Self {
        Self {
            message: String::new(),
            extras: Vec::new(),
        }
    }

    fn finish(self) -> String {
        if self.extras.is_empty() {
            self.message
        } else if self.message.is_empty() {
            self.extras.join(" ")
        } else {
            format!("{} {}", self.message, self.extras.join(" "))
        }
    }
}

impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.message = format!("{value:?}");
        } else {
            self.extras.push(format!("{}={value:?}", field.name()));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = value.to_string();
        } else {
            self.extras.push(format!("{}={value}", field.name()));
        }
    }
}

/// Minimal `tracing::Subscriber` routing events directly to a flushed log file.
pub struct FileTracingSubscriber {
    path: PathBuf,
    file: Option<Mutex<File>>,
}

impl FileTracingSubscriber {
    pub fn open(path: PathBuf) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Self {
            path,
            file: Some(Mutex::new(file)),
        })
    }

    fn should_log(metadata: &Metadata<'_>) -> bool {
        let level = *metadata.level();
        if level <= Level::INFO {
            true
        } else {
            level == Level::DEBUG && metadata.target().starts_with("twinkle_")
        }
    }

    fn write_line(&self, line: &str) {
        if let Some(mutex) = &self.file {
            if let Ok(mut f) = mutex.lock() {
                let _ = f.write_all(line.as_bytes());
                let _ = f.flush();
                return;
            }
        }
        if let Some(mutex) = GLOBAL_LOG_FILE.get() {
            if let Ok(mut f) = mutex.lock() {
                let _ = f.write_all(line.as_bytes());
                let _ = f.flush();
                return;
            }
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = f.write_all(line.as_bytes());
            let _ = f.flush();
        }
    }
}

impl Subscriber for FileTracingSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        Self::should_log(metadata)
    }

    fn new_span(&self, _span: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let meta = event.metadata();
        if !Self::should_log(meta) {
            return;
        }
        let mut visitor = MessageVisitor::new();
        event.record(&mut visitor);
        let line = format_line(meta.level().as_str(), meta.target(), &visitor.finish());
        self.write_line(&line);
    }

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

/// Initializes the global `tracing` file logger (with truncation) and panic hook.
pub fn init_logging() {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    trim_log_if_needed(&path, MAX_LOG_BYTES, TRIM_KEEP_BYTES);

    if let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = GLOBAL_LOG_FILE.set(Mutex::new(file));
    }

    let subscriber = FileTracingSubscriber {
        path,
        file: None,
    };
    let _ = tracing::subscriber::set_global_default(subscriber);

    std::panic::set_hook(Box::new(|info| {
        append_raw_line("PANIC", "twinkle_rs", &info.to_string());
    }));
}

/// Reads the trailing `max_lines` lines from `path` (lossy UTF-8). Returns empty if missing.
pub fn read_log_tail_from(path: &Path, max_lines: usize) -> std::io::Result<String> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(e) => return Err(e),
    };
    let text = String::from_utf8_lossy(&bytes);
    if max_lines == 0 {
        return Ok(String::new());
    }
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    Ok(lines[start..].join("\n"))
}

/// Reads the trailing `max_lines` lines from the active application log file.
pub fn read_log_tail(max_lines: usize) -> std::io::Result<String> {
    read_log_tail_from(&log_path(), max_lines)
}

/// Truncates `path` in place without unlinking an open handle (safe on Windows).
pub fn clear_log_at(path: &Path) -> std::io::Result<()> {
    use std::io::{Seek, SeekFrom};

    if path == log_path() {
        if let Some(mutex) = GLOBAL_LOG_FILE.get() {
            if let Ok(mut file) = mutex.lock() {
                file.set_len(0)?;
                file.seek(SeekFrom::Start(0))?;
                file.flush()?;
                return Ok(());
            }
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)?;
    drop(file);
    Ok(())
}

/// Clears the active application log file safely in place.
pub fn clear_log() -> std::io::Result<()> {
    clear_log_at(&log_path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_temp_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("twinkle_rs_log_test_{label}_{nanos}.log"))
    }

    #[test]
    fn trim_leaves_small_file_unchanged() {
        let path = unique_temp_path("small");
        let original = "line1\nline2\nline3\n";
        fs::write(&path, original).unwrap();

        trim_log_if_needed(&path, 1024, 128);
        let after = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);

        assert_eq!(after, original);
    }

    #[test]
    fn trim_truncates_large_file_on_newline_boundary() {
        let path = unique_temp_path("large");
        let mut content = String::new();
        for i in 0..200 {
            content.push_str(&format!("entry-{i:04}-payload-text\n"));
        }
        fs::write(&path, &content).unwrap();

        trim_log_if_needed(&path, 500, 120);
        let after = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);

        assert!(after.starts_with("--- log truncated ---\n"));
        let body = after.strip_prefix("--- log truncated ---\n").unwrap();
        assert!(body.len() <= 120);
        assert!(body.starts_with("entry-"));
        assert!(body.ends_with("entry-0199-payload-text\n"));
    }

    #[test]
    fn file_subscriber_writes_info_and_twinkle_debug_only() {
        let path = unique_temp_path("subscriber");
        let subscriber = FileTracingSubscriber::open(path.clone()).unwrap();

        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(target: "twinkle_core", code = 0x10, "brightness updated");
            tracing::debug!(target: "twinkle_core::ddc", "ddc retry ok");
            tracing::debug!(target: "external_crate", "should be filtered");
            tracing::warn!(target: "external_crate", "external warning");
        });

        let content = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_file(&path);

        assert!(content.contains("[INFO] [twinkle_core] brightness updated code=16"));
        assert!(content.contains("[DEBUG] [twinkle_core::ddc] ddc retry ok"));
        assert!(!content.contains("should be filtered"));
        assert!(content.contains("[WARN] [external_crate] external warning"));
    }

    #[test]
    fn read_log_tail_and_clear_log_work_cleanly() {
        let path = unique_temp_path("tail");
        assert_eq!(read_log_tail_from(&path, 10).unwrap(), "");
        fs::write(&path, "l1\nl2\nl3\nl4\nl5\n").unwrap();
        assert_eq!(read_log_tail_from(&path, 3).unwrap(), "l3\nl4\nl5");
        assert_eq!(read_log_tail_from(&path, 20).unwrap(), "l1\nl2\nl3\nl4\nl5");
        clear_log_at(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        let _ = fs::remove_file(&path);
    }
}
