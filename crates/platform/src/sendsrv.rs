use nacre_core::notch::send::{ascii_name, is_private, page_items, pct, token, url, PageItem};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_HEAD: u64 = 8 * 1024;
const MAX_CONN: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub sent: u64,
    pub total: u64,
    pub files_done: usize,
    pub active: bool,
}

pub struct Server {
    pub url: String,
    pub progress: Receiver<Progress>,
    pub transfers: Vec<TransferInfo>,
    stop: Arc<AtomicBool>,
    addr: SocketAddr,
}

#[derive(Clone, Debug)]
pub struct TransferInfo {
    pub name: String,
    pub display_name: String,
    pub size: u64,
    pub folder_files: Option<usize>,
}

enum Source {
    File(String),
    Folder(crate::sendzip::Folder),
}

struct Transfer {
    info: TransferInfo,
    source: Source,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_millis(300));
    }
}

fn lan_ip() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    match s.local_addr().ok()? {
        SocketAddr::V4(a) if is_private(a.ip().octets()) => Some(*a.ip()),
        _ => None,
    }
}

fn random10() -> Result<[u8; 10], String> {
    let mut b = [0u8; 10];
    // SAFETY: `b` is a valid mutable 10-byte stack buffer; `BCryptGenRandom` with
    // `BCRYPT_USE_SYSTEM_PREFERRED_RNG` and `None` algorithm handle writes `b.len()` bytes
    // into `b` and returns an `NTSTATUS` indicating success or failure.
    let status = unsafe {
        windows::Win32::Security::Cryptography::BCryptGenRandom(
            None,
            &mut b,
            windows::Win32::Security::Cryptography::BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    status.ok().map_err(|e| format!("generator acak gagal: {e}"))?;
    Ok(b)
}

struct Shared {
    files: Vec<Transfer>,
    page_items: Vec<PageItem>,
    reached: Mutex<Vec<u64>>,
    active: Mutex<usize>,
    tx: Mutex<Sender<Progress>>,
    last: Mutex<Instant>,
    notify: Box<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn report(&self, force: bool) {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if !force && last.elapsed() < Duration::from_millis(250) {
            return;
        }
        *last = Instant::now();
        let reached = self.reached.lock().unwrap_or_else(|e| e.into_inner());
        let total: u64 = self.files.iter().fold(0u64, |n, f| n.saturating_add(f.info.size));
        let p = Progress {
            sent: reached.iter().sum(),
            total,
            files_done: reached.iter().zip(&self.files).filter(|(r, f)| **r >= f.info.size).count(),
            active: *self.active.lock().unwrap_or_else(|e| e.into_inner()) > 0,
        };
        let _ = self.tx.lock().unwrap_or_else(|e| e.into_inner()).send(p);
        (self.notify)();
    }
}

struct Slot(Arc<AtomicUsize>);

impl Slot {
    fn take(live: &Arc<AtomicUsize>) -> Slot {
        live.fetch_add(1, Ordering::Relaxed);
        Slot(live.clone())
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

struct Deadline(TcpStream, Instant);

impl Read for Deadline {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let left = self.1.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.0.set_read_timeout(Some(left))?;
        self.0.read(b)
    }
}

fn respond(s: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
}

struct Chunked<'a>(&'a mut TcpStream);

impl Chunked<'_> {
    fn finish(&mut self) -> io::Result<()> {
        self.0.write_all(b"0\r\n\r\n")
    }
}

impl Write for Chunked<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() { return Ok(0); }
        write!(self.0, "{:X}\r\n", buf.len())?;
        self.0.write_all(buf)?;
        self.0.write_all(b"\r\n")?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> { self.0.flush() }
}

struct TransferProgress<'a, 'b> {
    out: Chunked<'a>,
    shared: &'b Shared,
    index: usize,
    sent: u64,
    total: u64,
}

impl Write for TransferProgress<'_, '_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.out.write(buf)?;
        self.sent = self.sent.saturating_add(n as u64);
        {
            let mut reached = self.shared.reached.lock().unwrap_or_else(|e| e.into_inner());
            reached[self.index] = self.sent.min(self.total);
        }
        self.shared.report(false);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> { self.out.flush() }
}

fn serve(mut s: TcpStream, tok: &str, sh: &Shared, en: bool) {
    let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
    let Ok(clone) = s.try_clone() else { return };
    let mut r = BufReader::new(Deadline(clone, Instant::now() + Duration::from_secs(10)).take(MAX_HEAD));
    let mut line = String::new();
    if r.read_line(&mut line).is_err() {
        return;
    }
    let mut done = false;
    loop {
        let mut h = Vec::new();
        match r.read_until(b'\n', &mut h) {
            Ok(0) | Err(_) => break,
            Ok(_) if h == b"\r\n" || h == b"\n" => {
                done = true;
                break;
            }
            _ => {}
        }
    }
    if !done {
        respond(&mut s, "431 Request Header Fields Too Large", "text/plain", b"");
        return;
    }
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if method != "GET" {
        respond(&mut s, "405 Method Not Allowed", "text/plain", b"");
        return;
    }
    let base = format!("/{tok}/");
    if path == format!("/{tok}") || path == base {
        respond(&mut s, "200 OK", "text/html; charset=utf-8", page_items(tok, &sh.page_items, en).as_bytes());
        return;
    }
    let Some(i) = path.strip_prefix(&format!("{base}f/")).and_then(|n| n.parse::<usize>().ok()).filter(|i| *i < sh.files.len()) else {
        respond(&mut s, "404 Not Found", "text/plain", b"");
        return;
    };
    let transfer = &sh.files[i];
    match &transfer.source {
        Source::File(fpath) => {
            let Ok(f) = std::fs::File::open(fpath) else {
                respond(&mut s, "404 Not Found", "text/plain", b"");
                return;
            };
            let size = f.metadata().map(|m| m.len()).unwrap_or(transfer.info.size);
            let mut limited = f.take(size);
            let name = &transfer.info.name;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {size}\r\nContent-Disposition: attachment; filename=\"{}\"; filename*=UTF-8''{}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                ascii_name(name), pct(name)
            );
            if s.write_all(head.as_bytes()).is_err() { return; }
            *sh.active.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            sh.report(true);
            let mut buf = vec![0u8; 64 * 1024];
            let mut sent = 0u64;
            loop {
                let n = match limited.read(&mut buf) { Ok(0) | Err(_) => break, Ok(n) => n };
                if s.write_all(&buf[..n]).is_err() { break; }
                sent += n as u64;
                let mut reached = sh.reached.lock().unwrap_or_else(|e| e.into_inner());
                reached[i] = reached[i].max(sent.min(transfer.info.size));
                drop(reached);
                sh.report(false);
            }
            *sh.active.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
            sh.report(true);
        }
        Source::Folder(folder) => {
            let name = &transfer.info.name;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nTransfer-Encoding: chunked\r\nContent-Disposition: attachment; filename=\"{}\"; filename*=UTF-8''{}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
                ascii_name(name), pct(name)
            );
            if s.write_all(head.as_bytes()).is_err() { return; }
            *sh.active.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            sh.report(true);
            let chunked = Chunked(&mut s);
            let mut out = TransferProgress { out: chunked, shared: sh, index: i, sent: 0, total: transfer.info.size };
            match crate::sendzip::stream(&mut out, folder) {
                Ok(_) => {
                    if let Err(e) = out.out.finish() {
                        crate::log::line("kirim", &format!("akhir respons ZIP gagal: {e}"));
                    } else {
                        let mut reached = sh.reached.lock().unwrap_or_else(|e| e.into_inner());
                        reached[i] = transfer.info.size;
                    }
                }
                Err(e) => crate::log::line("kirim", &format!("stream ZIP gagal: {e}")),
            }
            *sh.active.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
            sh.report(true);
        }
    }
}

pub fn start(paths: &[String], en: bool, notify: impl Fn() + Send + Sync + 'static) -> Result<Server, String> {
    let mut files = Vec::new();
    for p in paths {
        let path = std::path::Path::new(p);
        let metadata = match std::fs::symlink_metadata(path) { Ok(m) => m, Err(_) => continue };
        if crate::sendzip::is_reparse(&metadata) {
            crate::log::line("kirim", &format!("melewati symlink/junction sumber: {}", path.display()));
            continue;
        }
        if metadata.is_dir() {
            let folder = crate::sendzip::scan(path)?;
            let display_name = folder.root_name.clone();
            files.push(Transfer {
                info: TransferInfo { name: format!("{display_name}.zip"), display_name, size: folder.estimated_size, folder_files: Some(folder.files.len()) },
                source: Source::Folder(folder),
            });
        } else if metadata.is_file() || path.is_file() {
            let md = std::fs::metadata(path).ok().filter(|m| m.is_file());
            if let (Some(md), Some(name)) = (md, path.file_name()) {
                let name = name.to_string_lossy().to_string();
                files.push(Transfer { info: TransferInfo { display_name: name.clone(), name, size: md.len(), folder_files: None }, source: Source::File(p.clone()) });
            }
        }
    }
    if files.is_empty() {
        return Err("tidak ada berkas atau folder yang dapat dikirim".into());
    }
    let ip = if std::env::var_os("NACRE_SEND_LOOPBACK").is_some() { Ipv4Addr::LOCALHOST } else { lan_ip().ok_or("tidak tersambung ke jaringan lokal")? };
    let listener = TcpListener::bind((ip, 0)).map_err(|e| e.to_string())?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    let tok = token(&random10()?);
    let link = url(ip.octets(), addr.port(), &tok);
    let page_items: Vec<PageItem> = files.iter().map(|f| PageItem { name: f.info.name.clone(), size: f.info.size, folder_files: f.info.folder_files }).collect();
    let (tx, rx) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let n = files.len();
    let transfers = files.iter().map(|f| f.info.clone()).collect();
    let sh = Arc::new(Shared { files, page_items, reached: Mutex::new(vec![0; n]), active: Mutex::new(0), tx: Mutex::new(tx), last: Mutex::new(Instant::now()), notify: Box::new(notify) });
    let stop2 = stop.clone();
    let live = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            if stop2.load(Ordering::Relaxed) {
                break;
            }
            let Ok(c) = conn else { continue };
            let ok = matches!(c.peer_addr(), Ok(SocketAddr::V4(a)) if is_private(a.ip().octets()) || a.ip().is_loopback());
            if !ok || live.load(Ordering::Relaxed) >= MAX_CONN {
                continue;
            }
            let slot = Slot::take(&live);
            let (sh, tok) = (sh.clone(), tok.clone());
            let _ = std::thread::Builder::new().spawn(move || {
                let _slot = slot;
                serve(c, &tok, &sh, en)
            });
        }
    });
    crate::log::line("kirim", &format!("sesi dimulai: {n} berkas, port {}", addr.port()));
    Ok(Server { url: link, progress: rx, transfers, stop, addr })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(tag: &str) -> Server {
        std::env::set_var("NACRE_SEND_LOOPBACK", "1");
        let p = std::env::temp_dir().join(format!("nacre-send-{tag}-{}.txt", std::process::id()));
        std::fs::write(&p, b"halo").unwrap();
        start(&[p.to_string_lossy().to_string()], true, || {}).unwrap()
    }

    fn ask(addr: SocketAddr, req: &[u8]) -> String {
        let mut c = TcpStream::connect(addr).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let _ = c.write_all(req);
        let mut out = String::new();
        let _ = c.read_to_string(&mut out);
        out
    }

    #[test]
    fn header_kebesaran_ditolak() {
        let srv = server("head");
        let mut req = b"GET /x HTTP/1.1\r\nX-Pad: ".to_vec();
        req.resize(req.len() + 20 * 1024, b'a');
        req.extend(b"\r\n\r\n");
        assert!(ask(srv.addr, &req).starts_with("HTTP/1.1 431"));
        let tok = srv.url.rsplit('/').find(|s| !s.is_empty()).unwrap().to_string();
        assert!(ask(srv.addr, format!("GET /{tok}/ HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn header_non_utf8_tetap_dilayani() {
        let srv = server("utf8");
        assert!(ask(srv.addr, b"GET /x HTTP/1.1\r\nX-A: \xff\xfe\r\n\r\n").starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn folder_is_served_as_chunked_utf8_zip() {
        std::env::set_var("NACRE_SEND_LOOPBACK", "1");
        let root = std::env::temp_dir().join(format!("nacre-send-folder-{}-資料", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("子")).unwrap();
        std::fs::write(root.join("子/記録.txt"), b"folder payload").unwrap();
        let srv = start(&[root.to_string_lossy().to_string()], true, || {}).unwrap();
        assert_eq!(srv.transfers[0].folder_files, Some(1));
        let tok = srv.url.rsplit('/').find(|s| !s.is_empty()).unwrap();
        let response = ask_bytes(srv.addr, format!("GET /{tok}/f/0 HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes());
        let split = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        assert!(std::str::from_utf8(&response[..split]).unwrap().contains("Transfer-Encoding: chunked"));
        let mut body = Vec::new();
        let mut pos = split;
        loop {
            let end = response[pos..].windows(2).position(|w| w == b"\r\n").unwrap() + pos;
            let size = usize::from_str_radix(std::str::from_utf8(&response[pos..end]).unwrap(), 16).unwrap();
            pos = end + 2;
            if size == 0 { break; }
            body.extend_from_slice(&response[pos..pos + size]);
            pos += size + 2;
        }
        assert!(body.starts_with(b"PK\x03\x04"));
        assert!(body.windows("資料/子/記録.txt".len()).any(|w| w == "資料/子/記録.txt".as_bytes()));
        assert!(body.windows(4).any(|w| w == b"PK\x05\x06"));
        drop(srv);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn ask_bytes(addr: SocketAddr, req: &[u8]) -> Vec<u8> {
        let mut c = TcpStream::connect(addr).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        c.write_all(req).unwrap();
        let mut out = Vec::new();
        c.read_to_end(&mut out).unwrap();
        out
    }

    #[test]
    fn batas_waktu_total_bukan_per_baca() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut c = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (s, _) = l.accept().unwrap();
        std::thread::spawn(move || while c.write_all(b"a").is_ok() { std::thread::sleep(Duration::from_millis(50)) });
        let t = Instant::now();
        let mut r = BufReader::new(Deadline(s, t + Duration::from_millis(300)).take(100));
        let e = r.read_line(&mut String::new()).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::TimedOut);
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
    }

    #[test]
    fn koneksi_dibatasi() {
        let srv = server("conn");
        let idle: Vec<TcpStream> = (0..MAX_CONN).map(|_| TcpStream::connect(srv.addr).unwrap()).collect();
        let mut extra = TcpStream::connect(srv.addr).unwrap();
        extra.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let r = extra.read(&mut [0u8; 1]);
        let closed = matches!(r, Ok(0)) || matches!(&r, Err(e) if matches!(e.kind(), std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionAborted));
        assert!(closed, "koneksi ke-{} harus langsung ditutup: {r:?}", MAX_CONN + 1);
        drop(idle);
        let t = Instant::now();
        while !ask(srv.addr, b"POST / HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 405") {
            assert!(t.elapsed() < Duration::from_secs(3), "slot tidak kembali");
        }
    }
}
