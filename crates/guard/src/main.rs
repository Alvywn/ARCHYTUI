#![windows_subsystem = "windows"]

use nacre_platform::process::{wait_for_exit, WaitOutcome};
use nacre_platform::shell::taskbar;
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let Some(first) = args.next() else { return };
    if first == "--restore" {
        nacre_platform::desktopicons::set_visible(true);
        if let Some(app_data) = std::env::var_os("APPDATA") {
            let opening = PathBuf::from(app_data).join("ARCHYT").join("opening.txt");
            if opening.exists() {
                let _ = nacre_platform::wins::park::restore_file(&opening);
            }
        }
        return;
    }
    let Some(marker) = args.next() else { return };
    let Ok(pid) = first.to_string_lossy().parse::<u32>() else { return };
    let marker = PathBuf::from(marker);

    nacre_platform::log::init(marker.with_file_name("archyt-guard.log"));
    nacre_platform::log::line("guard", &format!("menunggu pid {pid}"));

    if wait_for_exit(pid) == WaitOutcome::Unknown {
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
            Some(m) if m.pid != pid => return,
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
