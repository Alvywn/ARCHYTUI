#![windows_subsystem = "windows"]

use nacre_platform::process::{wait_for_exit, WaitOutcome};
use nacre_platform::shell::taskbar;
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let Some(first) = args.next() else { return };
    if first == "--restore" {
        let config_dir = std::env::var_os("NACRE_CONFIG_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("ARCHYT")));
        let Some(config_dir) = config_dir else { return };
        nacre_platform::log::init(config_dir.join("archyt-guard.log"));
        if nacre_platform::recovery::notify_running_app() {
            nacre_platform::log::line("recovery", "restore request sent to running ARCHYT");
            return;
        }
        let restored = nacre_platform::recovery::restore_files(&config_dir);
        let taskbar = nacre_platform::shell::taskbar::recover_leftover(&config_dir.join("taskbar_hidden.flag"));
        nacre_platform::log::line("recovery", &format!("standalone taskbar_ok={taskbar} parked={} opening={}", restored.parked, restored.opening));
        return;
    }
    let Some(marker) = args.next() else { return };
    let Ok(parent_pid) = first.to_string_lossy().parse::<u32>() else { return };
    let marker = PathBuf::from(marker);

    nacre_platform::log::init(marker.with_file_name("archyt-guard.log"));
    let pid_file = marker.with_file_name("guard.pid");
    let guard_pid = std::process::id();
    if let Err(e) = std::fs::write(&pid_file, guard_pid.to_string()) {
        nacre_platform::log::line("guard", &format!("status file gagal: {e}"));
    }
    let _status = GuardStatus { path: pid_file, pid: guard_pid };
    nacre_platform::log::line("guard", &format!("menunggu pid {parent_pid}"));

    if wait_for_exit(parent_pid) == WaitOutcome::Unknown {
        nacre_platform::log::line("guard", "tidak bisa memastikan proses induk; keluar tanpa tindakan");
        return;
    }

    nacre_platform::desktopicons::set_visible(true);
    nacre_platform::log::line("guard", "ikon desktop dipulihkan");

    let parked = marker.with_file_name("parked.txt");
    if parked.exists() {
        let n = nacre_platform::wins::park::restore_file(&parked);
        nacre_platform::log::line("guard", &format!("{n} jendela terparkir dikembalikan"));
    }

    let opening = marker.with_file_name("opening.txt");
    if opening.exists() {
        let n = nacre_platform::wins::park::restore_file(&opening);
        nacre_platform::log::line("guard", &format!("{n} jendela sedang dibuka dikembalikan"));
    }

    let cur_flag = marker.with_file_name("cursors_replaced.flag");
    if nacre_platform::cursors::flagged(&cur_flag) {
        nacre_platform::cursors::restore(&cur_flag);
        nacre_platform::log::line("guard", "kursor sistem dipulihkan");
    }

    for _ in 0..120 {
        match taskbar::read_marker(&marker) {
            Some(m) if m.pid != parent_pid => return,
            None if !marker.exists() => return,
            _ => {}
        }
        if taskbar::recover_leftover(&marker) && !marker.exists() {
            nacre_platform::log::line("guard", "taskbar dipulihkan");
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    nacre_platform::log::line("guard", "menyerah setelah 30 s");
}

struct GuardStatus {
    path: PathBuf,
    pid: u32,
}

impl Drop for GuardStatus {
    fn drop(&mut self) {
        let expected = self.pid.to_string();
        if std::fs::read_to_string(&self.path).ok().as_deref() == Some(expected.as_str()) {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}
