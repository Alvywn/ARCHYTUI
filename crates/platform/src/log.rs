use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::OnceLock;

static PATH: OnceLock<PathBuf> = OnceLock::new();
const MAX_BYTES: u64 = 256 * 1024;
const SMART_MAX_LINES: usize = 200;
static SMART_ENABLED: AtomicBool = AtomicBool::new(false);
static SMART_LINES: AtomicUsize = AtomicUsize::new(0);

pub fn init(path: PathBuf) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(&path).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    let _ = PATH.set(path);
}

pub fn line(what: &str, detail: &str) {
    let Some(path) = PATH.get() else { return };
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{secs} pid={} {what}: {detail}", std::process::id());
    }
}

/// Enables the bounded Smart-mode diagnostic stream for this process session.
pub fn configure_smart_diagnostics(enabled: bool) {
    SMART_LINES.store(0, Ordering::Relaxed);
    SMART_ENABLED.store(enabled, Ordering::Release);
}

pub fn smart_diagnostics_enabled() -> bool {
    SMART_ENABLED.load(Ordering::Acquire)
}

/// Writes at most 200 timestamped Smart diagnostics per process session.
pub fn smart_line(detail: &str) {
    if !smart_diagnostics_enabled() {
        return;
    }
    let mut current = SMART_LINES.load(Ordering::Relaxed);
    loop {
        if current >= SMART_MAX_LINES {
            return;
        }
        match SMART_LINES.compare_exchange_weak(
            current,
            current + 1,
            Ordering::AcqRel,
            Ordering::Relaxed,
        ) {
            Ok(_) => break,
            Err(actual) => current = actual,
        }
    }
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    line("smart", &format!("ts_ms={millis} {detail}"));
}
