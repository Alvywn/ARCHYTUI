use nacre_core::notch::lrclib::{self, Track};
use nacre_core::notch::lyrics;
use std::path::{Path, PathBuf};
use std::io::Read;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::Foundation::Uri;
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::Web::Http::HttpClient;
use windows_core::HSTRING;

const NONE_TTL: Duration = Duration::from_secs(3 * 24 * 3600);
const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_BODY_BYTES: u64 = 1024 * 1024;

pub struct Request {
    pub track: Track,
    pub online: bool,
    pub local_dir: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Local,
    Lrclib,
    None,
}

pub struct Answer {
    pub key: String,
    pub text: Option<String>,
    pub source: Source,
}

pub struct Lyrics {
    pub requests: Sender<Request>,
    pub answers: Receiver<Answer>,
}

fn file_safe(s: &str) -> String {
    s.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '_' } else { c }).collect::<String>().trim().to_string()
}

fn local_file(dir: &Path, t: &Track) -> Option<String> {
    let mut want = Vec::new();
    if !t.artist.is_empty() {
        want.push(format!("{} - {}.lrc", file_safe(&t.artist), file_safe(&t.title)).to_lowercase());
    }
    want.push(format!("{}.lrc", file_safe(&t.title)).to_lowercase());
    for w in &want {
        let p = dir.join(w);
        let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
        if !meta.file_type().is_file() || !lyrics::valid_lrc_size(meta.len()) { continue; }
        let mut raw = Vec::new();
        let Ok(file) = std::fs::File::open(p) else { continue };
        if file.take(lyrics::MAX_LRC_BYTES + 1).read_to_end(&mut raw).is_err() { continue; }
        if !lyrics::valid_lrc_size(raw.len() as u64) { continue; }
        if let Ok(text) = String::from_utf8(raw) { return Some(text); }
    }
    None
}

pub fn validate_local_folder(path: &Path) -> Option<PathBuf> {
    use std::path::Component;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, FILE_ATTRIBUTE_REPARSE_POINT};
    use windows::core::PCWSTR;

    if !path.is_absolute() { return None; }
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 { return None; }
    let Component::Prefix(prefix) = path.components().next()? else { return None };
    let mut root: Vec<u16> = prefix.as_os_str().encode_wide().collect();
    root.extend(['\\' as u16, 0]);
    // SAFETY: `root` is NUL-terminated UTF-16 and remains alive for the synchronous API call.
    let drive = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
    const DRIVE_NO_ROOT_DIR: u32 = 1;
    const DRIVE_REMOTE: u32 = 4;
    if drive == DRIVE_REMOTE || drive == DRIVE_NO_ROOT_DIR { return None; }
    std::fs::canonicalize(path).ok()
}

pub fn selected_local_folder(config_dir: &Path) -> Option<PathBuf> {
    let file = config_dir.join("lyrics_folder.txt");
    let meta = std::fs::metadata(&file).ok()?;
    if !meta.is_file() || meta.len() > 32 * 1024 { return None; }
    let raw = std::fs::read_to_string(file).ok()?;
    let path = PathBuf::from(raw.trim());
    validate_local_folder(&path)
}

pub fn save_local_folder(config_dir: &Path, path: &Path) -> std::io::Result<PathBuf> {
    let checked = validate_local_folder(path).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "folder lirik harus direktori lokal"))?;
    let text = checked.to_str().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "jalur tidak dapat disimpan"))?;
    std::fs::create_dir_all(config_dir)?;
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temp = config_dir.join(format!("lyrics_folder.{}.{nonce}.tmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
    if let Err(error) = std::io::Write::write_all(&mut file, text.as_bytes()) {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    drop(file);
    if let Err(error) = std::fs::rename(&temp, config_dir.join("lyrics_folder.txt")) {
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    Ok(checked)
}

fn finish(status: impl Fn() -> Option<i32>, cancel: impl Fn(), limit: Duration) -> bool {
    let start = Instant::now();
    loop {
        if crate::gamemode::background_paused() {
            cancel();
            return false;
        }
        match status() {
            Some(1) => return true,
            Some(0) => {}
            _ => return false,
        }
        if start.elapsed() > limit {
            cancel();
            return false;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn http_get(url: &str) -> Option<(i32, String)> {
    if crate::gamemode::background_paused() { return None; }
    let client = HttpClient::new().ok()?;
    if let Ok(h) = client.DefaultRequestHeaders() {
        if let Ok(ua) = h.UserAgent() {
            let _ = ua.TryParseAdd(&HSTRING::from(concat!("ARCHYT/", env!("CARGO_PKG_VERSION"))));
        }
    }
    let op = client.GetAsync(&Uri::CreateUri(&HSTRING::from(url)).ok()?).ok()?;
    if !finish(|| op.Status().ok().map(|s| s.0), || drop(op.Cancel()), TIMEOUT) {
        return None;
    }
    let resp = op.GetResults().ok()?;
    let status = resp.StatusCode().ok()?.0;
    let content = resp.Content().ok()?;
    if let Ok(headers) = content.Headers() {
        if let Ok(cl) = headers.ContentLength() {
            if cl.Value().is_ok_and(|len| len > MAX_BODY_BYTES) {
                return None;
            }
        }
    }
    let mut known_len = 0u64;
    if content.TryComputeLength(&mut known_len).is_ok_and(|ok| ok) && known_len > MAX_BODY_BYTES {
        return None;
    }
    let stream_op = content.ReadAsInputStreamAsync().ok()?;
    if !finish(|| stream_op.Status().ok().map(|s| s.0), || drop(stream_op.Cancel()), TIMEOUT) {
        return None;
    }
    let stream = stream_op.GetResults().ok()?;
    let start = Instant::now();
    let mut raw = Vec::new();
    let chunk_cap: u32 = 16 * 1024;
    loop {
        let left = TIMEOUT.saturating_sub(start.elapsed());
        if left.is_zero() {
            return None;
        }
        let buf = Buffer::Create(chunk_cap).ok()?;
        let read_op = stream.ReadAsync(&buf, chunk_cap, InputStreamOptions::Partial).ok()?;
        if !finish(|| read_op.Status().ok().map(|s| s.0), || drop(read_op.Cancel()), left) {
            return None;
        }
        let got = read_op.GetResults().ok()?;
        let len = got.Length().ok()? as usize;
        if len == 0 {
            break;
        }
        if (raw.len() + len) as u64 > MAX_BODY_BYTES {
            return None;
        }
        let reader = DataReader::FromBuffer(&got).ok()?;
        let mut tmp = vec![0u8; len];
        reader.ReadBytes(&mut tmp).ok()?;
        raw.extend_from_slice(&tmp);
    }
    let body = String::from_utf8(raw).ok()?;
    Some((status, body))
}

fn ask_lrclib(t: &Track) -> Result<Option<lrclib::Found>, ()> {
    if let Some(url) = lrclib::get_url(t) {
        match http_get(&url) {
            Some((200, body)) => {
                if let Some(f) = lrclib::parse_get(&body) {
                    return Ok(Some(f));
                }
            }
            Some((404, _)) => {}
            Some(_) | None => return Err(()),
        }
    }
    let Some(url) = lrclib::search_url(t) else { return Ok(None) };
    match http_get(&url) {
        Some((200, body)) => Ok(lrclib::pick_search(&body, t.duration_s)),
        Some((404, _)) => Ok(None),
        _ => Err(()),
    }
}

fn lookup(dir: &Path, req: &Request) -> Answer {
    let t = &req.track;
    let key = lrclib::cache_key(t);
    if let Some(s) = local_file(dir, t) {
        return Answer { key, text: Some(s), source: Source::Local };
    }
    if let Some(folder) = req.local_dir.as_deref().and_then(validate_local_folder) {
        if folder != dir {
            if let Some(s) = local_file(&folder, t) {
                return Answer { key, text: Some(s), source: Source::Local };
            }
        }
    }
    let cache = dir.join("cache");
    let hit = cache.join(format!("{key}.lrc"));
    if let Ok(s) = std::fs::read_to_string(&hit) {
        return Answer { key, text: Some(s), source: Source::Lrclib };
    }
    let none = cache.join(format!("{key}.none"));
    let fresh_none = std::fs::metadata(&none)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < NONE_TTL);
    if fresh_none || !req.online {
        return Answer { key, text: None, source: Source::None };
    }
    match ask_lrclib(t) {
        Ok(Some(f)) => {
            let text = f.text();
            let _ = std::fs::create_dir_all(&cache);
            let _ = std::fs::write(&hit, &text);
            crate::log::line("lirik", &format!("LRCLIB: ditemukan ({} byte)", text.len()));
            Answer { key, text: Some(text), source: Source::Lrclib }
        }
        Ok(None) => {
            let _ = std::fs::create_dir_all(&cache);
            let _ = std::fs::write(&none, b"");
            crate::log::line("lirik", "LRCLIB: tidak ada");
            Answer { key, text: None, source: Source::None }
        }
        Err(()) => {
            crate::log::line("lirik", "LRCLIB: gagal (jaringan/batas waktu)");
            Answer { key, text: None, source: Source::None }
        }
    }
}

pub fn spawn(dir: PathBuf, notify: impl Fn() + Send + 'static) -> Lyrics {
    let (req_tx, req_rx) = channel::<Request>();
    let (ans_tx, ans_rx) = channel::<Answer>();
    let _ = std::fs::create_dir_all(&dir);
    std::thread::spawn(move || {
        let com = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED).is_ok() };
        while let Ok(mut req) = req_rx.recv() {
            while let Ok(newer) = req_rx.try_recv() {
                req = newer;
            }
            if crate::gamemode::background_paused() { continue; }
            let a = lookup(&dir, &req);
            if ans_tx.send(a).is_err() {
                break;
            }
            if !crate::gamemode::background_paused() { notify(); }
        }
        if com {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    });
    Lyrics { requests: req_tx, answers: ans_rx }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_lrc_is_found_case_insensitively_and_names_are_file_safe() {
        let dir = std::env::temp_dir().join(format!("archyt-lyrics-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("coldplay - clocks.LRC"), "[00:01.00]Lights go out").unwrap();
        let t = Track { title: "Clocks".into(), artist: "Coldplay".into(), album: String::new(), duration_s: None };
        assert_eq!(local_file(&dir, &t).as_deref(), Some("[00:01.00]Lights go out"));
        let other = Track { title: "AC/DC: T.N.T?".into(), ..t.clone() };
        assert_eq!(local_file(&dir, &other), None);
        assert_eq!(file_safe("AC/DC: T.N.T?"), "AC_DC_ T.N.T_");
        let a = lookup(&dir, &Request { track: t, online: false, local_dir: None });
        assert_eq!(a.source, Source::Local);
        let none = lookup(&dir, &Request { track: other, online: false, local_dir: None });
        assert_eq!((none.text, none.source), (None, Source::None), "luring: tidak menyentuh jaringan");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_lrc_rejects_oversized_files() {
        let dir = std::env::temp_dir().join(format!("archyt-lyrics-size-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("song.lrc"), vec![b'x'; lyrics::MAX_LRC_BYTES as usize + 1]).unwrap();
        let track = Track { title: "Song".into(), artist: String::new(), album: String::new(), duration_s: None };
        assert_eq!(local_file(&dir, &track), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn selected_lyrics_folder_round_trips_as_a_local_path() {
        let root = std::env::temp_dir().join(format!("archyt-lyrics-folder-{}", std::process::id()));
        let selected = root.join("selected");
        let _ = std::fs::create_dir_all(&selected);
        let stored = save_local_folder(&root, &selected).unwrap();
        assert_eq!(selected_local_folder(&root), Some(stored));
        assert!(root.join("lyrics_folder.txt").is_file());
        let second = root.join("second");
        std::fs::create_dir_all(&second).unwrap();
        let replaced = save_local_folder(&root, &second).unwrap();
        assert_eq!(selected_local_folder(&root), Some(replaced));
        std::fs::write(root.join("lyrics_folder.txt"), "\\\\server\\share").unwrap();
        assert_eq!(selected_local_folder(&root), None, "network UNC paths are rejected");
        let _ = std::fs::remove_dir_all(&root);
    }
}
