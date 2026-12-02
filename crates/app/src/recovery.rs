use crate::paths;
use nacre_platform::process;
use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const LAYOUT_FILES: [&str; 3] = ["pins.txt", "cc_layout.txt", "widgets.txt"];

pub fn guard_running() -> bool {
    let pid_file = paths::config_dir().join("guard.pid");
    let Ok(value) = std::fs::read_to_string(pid_file) else {
        return false;
    };
    value.trim().parse::<u32>().is_ok_and(process::is_alive)
}

fn clean_line(line: &str, max_chars: usize) -> String {
    let clean: String = line
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect();
    if line.chars().count() > max_chars {
        format!("{clean}\u{2026}")
    } else {
        clean
    }
}

pub fn log_tail() -> Vec<String> {
    const MAX_LOG_TAIL_BYTES: u64 = 1024 * 1024;
    let Ok(mut file) = std::fs::File::open(paths::log()) else {
        return vec![crate::prefs::tr("Log belum tersedia.").to_string()];
    };
    let start = file.metadata().map(|m| m.len()).unwrap_or(0).saturating_sub(MAX_LOG_TAIL_BYTES);
    if file.seek(SeekFrom::Start(start)).is_err() {
        return vec![crate::prefs::tr("Log belum tersedia.").to_string()];
    }
    let mut bytes = Vec::new();
    let _ = file.take(MAX_LOG_TAIL_BYTES).read_to_end(&mut bytes);
    let mut content = String::from_utf8_lossy(&bytes).into_owned();
    if start > 0 {
        if let Some(newline) = content.find('\n') {
            content.drain(..=newline);
        }
    }
    let mut tail = VecDeque::with_capacity(50);
    for line in content.lines() {
        if tail.len() == 50 {
            tail.pop_front();
        }
        tail.push_back(clean_line(line, 96));
    }
    if tail.is_empty() {
        vec![crate::prefs::tr("Log belum tersedia.").to_string()]
    } else {
        tail.into_iter().collect()
    }
}

pub fn summary_lines() -> Vec<String> {
    vec![
        format!(
            "{}: {}",
            crate::prefs::tr("Versi"),
            env!("CARGO_PKG_VERSION")
        ),
        format!(
            "{}: {}",
            crate::prefs::tr("Guard"),
            crate::prefs::tr(if guard_running() {
                "Berjalan"
            } else {
                "Tidak berjalan"
            })
        ),
    ]
}

pub fn diagnostic_text() -> String {
    let mut lines = summary_lines();
    lines.push(String::new());
    lines.extend(log_tail());
    lines.join("\r\n")
}

fn backup_path(source: &Path, stamp: u128) -> PathBuf {
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("layout");
    let mut n = 0u32;
    loop {
        let suffix = if n == 0 {
            String::new()
        } else {
            format!("-{n}")
        };
        let candidate = source.with_file_name(format!("{name}.{stamp}{suffix}.bak"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

pub fn reset_layout_files() -> std::io::Result<Vec<PathBuf>> {
    let dir = paths::config_dir();
    std::fs::create_dir_all(&dir)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for name in LAYOUT_FILES {
        let source = dir.join(name);
        if !source.exists() {
            continue;
        }
        let backup = backup_path(&source, stamp);
        if let Err(error) = std::fs::rename(&source, &backup) {
            for (original, saved) in moved.iter().rev() {
                let _ = std::fs::rename(saved, original);
            }
            return Err(error);
        }
        moved.push((source, backup));
    }
    Ok(moved.into_iter().map(|(_, backup)| backup).collect())
}

pub fn restore_runtime() {
    crate::stage::shutdown();
    crate::fx::restore_all();
    let taskbar_ok = nacre_platform::shell::taskbar::restore();
    let counts = nacre_platform::recovery::restore_files(&paths::config_dir());
    crate::dock::request_appbar_resync();
    nacre_platform::log::line(
        "recovery",
        &format!(
            "manual taskbar_ok={taskbar_ok} parked={} opening={}",
            counts.parked, counts.opening
        ),
    );
    crate::mainwin::TAKEOVER_ALLOWED.store(false, std::sync::atomic::Ordering::Relaxed);
}
