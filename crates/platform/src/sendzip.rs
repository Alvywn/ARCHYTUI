use nacre_core::notch::zip::{self, Entry};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[cfg(windows)]
use std::os::windows::io::AsRawHandle;

#[cfg(windows)]
const REPARSE_POINT: u32 = 0x400;

#[derive(Clone, Debug)]
pub struct SourceEntry {
    pub entry: Entry,
    pub path: PathBuf,
    final_path: PathBuf,
    modified: Option<SystemTime>,
}

pub struct Folder {
    pub root_name: String,
    pub files: Vec<SourceEntry>,
    pub estimated_size: u64,
    root_final: PathBuf,
}

fn path_key(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('/', "\\");
    let without_device_prefix = raw.strip_prefix("\\\\?\\").unwrap_or(&raw);
    without_device_prefix.trim_end_matches('\\').to_lowercase()
}

fn is_within(root: &Path, path: &Path) -> bool {
    path_key(path)
        .strip_prefix(&format!("{}\\", path_key(root)))
        .is_some()
}

#[cfg(windows)]
fn final_path(file: &File, _fallback: &Path) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{GetFinalPathNameByHandleW, VOLUME_NAME_DOS};
    let mut buffer = vec![0u16; 32_768];
    // SAFETY: `file` owns a live Windows file handle and `buffer` is a writable slice whose
    // capacity is passed to the documented Win32 API; the API writes at most that many UTF-16 units.
    let n = unsafe {
        GetFinalPathNameByHandleW(
            HANDLE(file.as_raw_handle() as *mut _),
            &mut buffer,
            VOLUME_NAME_DOS,
        )
    };
    if n == 0 || n as usize >= buffer.len() {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsString::from_wide(
        &buffer[..n as usize],
    )))
}

#[cfg(not(windows))]
fn final_path(file: &File, fallback: &Path) -> Option<PathBuf> {
    use std::os::fd::AsRawFd;
    let _ = file.as_raw_fd();
    fs::canonicalize(fallback).ok()
}

#[cfg(windows)]
pub(crate) fn is_reparse(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(windows))]
pub(crate) fn is_reparse(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

fn err_label(e: zip::Error) -> &'static str {
    match e {
        zip::Error::InvalidRoot => "nama folder tidak valid",
        zip::Error::UnsafePath => "jalur entri tidak aman",
        zip::Error::NameTooLong => "nama di dalam folder terlalu panjang",
        zip::Error::TooManyFiles => "folder melebihi batas 5.000 file",
        zip::Error::TooDeep => "folder melebihi batas kedalaman 64",
        zip::Error::TooLarge => "folder melebihi batas ukuran 4 GB",
        zip::Error::DuplicatePath => "jalur entri duplikat",
        zip::Error::Zip32Limit => "arsip melampaui batas format ZIP32",
    }
}

pub fn scan(root: &Path) -> Result<Folder, String> {
    let meta = fs::symlink_metadata(root).map_err(|e| format!("folder tidak dapat dibaca: {e}"))?;
    if is_reparse(&meta) || !meta.is_dir() {
        return Err("sumber bukan folder biasa (symlink/junction tidak diikuti)".into());
    }
    let root_final = fs::canonicalize(root)
        .map_err(|e| format!("folder tidak dapat dipastikan jalurnya: {e}"))?;
    let root_name = root
        .file_name()
        .ok_or("nama folder tidak valid")?
        .to_string_lossy()
        .to_string();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut discovered: Vec<(String, PathBuf, PathBuf, u64, Option<SystemTime>)> = Vec::new();
    let mut total = 0u64;
    while let Some((dir, depth)) = stack.pop() {
        let entries =
            fs::read_dir(&dir).map_err(|e| format!("folder tidak dapat dipindai: {e}"))?;
        for item in entries {
            let item = item.map_err(|e| format!("entri folder tidak dapat dibaca: {e}"))?;
            let path = item.path();
            let metadata = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(e) => {
                    crate::log::line(
                        "kirim",
                        &format!("melewati entri yang hilang: {} ({e})", path.display()),
                    );
                    continue;
                }
            };
            if is_reparse(&metadata) {
                crate::log::line(
                    "kirim",
                    &format!("melewati symlink/junction: {}", path.display()),
                );
                continue;
            }
            if metadata.is_dir() {
                let next_depth = depth + 1;
                if next_depth + 1 > zip::MAX_DEPTH {
                    return Err(err_label(zip::Error::TooDeep).into());
                }
                stack.push((path, next_depth));
                continue;
            }
            if !metadata.is_file() {
                crate::log::line(
                    "kirim",
                    &format!("melewati entri non-file: {}", path.display()),
                );
                continue;
            }
            if discovered.len() >= zip::MAX_FILES {
                return Err(err_label(zip::Error::TooManyFiles).into());
            }
            total = total
                .checked_add(metadata.len())
                .ok_or_else(|| err_label(zip::Error::TooLarge).to_string())?;
            if total > zip::MAX_TOTAL_BYTES {
                return Err(err_label(zip::Error::TooLarge).into());
            }
            let relative = path
                .strip_prefix(root)
                .map_err(|_| err_label(zip::Error::UnsafePath))?;
            let rel = relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let canonical = match fs::canonicalize(&path) {
                Ok(p) if is_within(&root_final, &p) => p,
                _ => {
                    crate::log::line(
                        "kirim",
                        &format!("melewati jalur yang keluar dari folder: {}", path.display()),
                    );
                    continue;
                }
            };
            discovered.push((
                rel,
                path,
                canonical,
                metadata.len(),
                metadata.modified().ok(),
            ));
        }
    }
    let inputs: Vec<(String, u64)> = discovered
        .iter()
        .map(|(name, _, _, size, _)| (name.clone(), *size))
        .collect();
    let entries = zip::build_entries(&root_name, &inputs).map_err(|e| err_label(e).to_string())?;
    let files = entries
        .into_iter()
        .zip(discovered)
        .map(|(entry, (_, path, final_path, _, modified))| SourceEntry {
            entry,
            path,
            final_path,
            modified,
        })
        .collect::<Vec<_>>();
    let estimated_size =
        zip::estimated_size(&files.iter().map(|f| f.entry.clone()).collect::<Vec<_>>())
            .map_err(|e| err_label(e).to_string())?;
    Ok(Folder {
        root_name,
        files,
        estimated_size,
        root_final,
    })
}

#[derive(Debug)]
struct Central {
    name: Vec<u8>,
    crc: u32,
    size: u32,
    offset: u32,
}

fn put<W: Write>(out: &mut W, offset: &mut u64, bytes: &[u8]) -> io::Result<()> {
    out.write_all(bytes)?;
    *offset = offset.saturating_add(bytes.len() as u64);
    Ok(())
}

fn u16le(out: &mut Vec<u8>, n: u16) {
    out.extend_from_slice(&n.to_le_bytes());
}
fn u32le(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for b in bytes {
        crc ^= *b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc
}

fn write_local_header<W: Write>(out: &mut W, offset: &mut u64, name: &[u8]) -> io::Result<()> {
    let mut h = Vec::with_capacity(30 + name.len());
    u32le(&mut h, 0x0403_4b50);
    u16le(&mut h, 20);
    u16le(&mut h, 0x0808); // UTF-8 name plus data descriptor follows the streamed data.
    u16le(&mut h, 0); // Stored, no compression.
    u16le(&mut h, 0);
    u16le(&mut h, 0x0021); // DOS date 1980-01-01.
    u32le(&mut h, 0);
    u32le(&mut h, 0);
    u32le(&mut h, 0);
    u16le(&mut h, name.len() as u16);
    u16le(&mut h, 0);
    h.extend_from_slice(name);
    put(out, offset, &h)
}

fn write_descriptor<W: Write>(
    out: &mut W,
    offset: &mut u64,
    crc: u32,
    size: u32,
) -> io::Result<()> {
    let mut d = Vec::with_capacity(16);
    u32le(&mut d, 0x0807_4b50);
    u32le(&mut d, crc);
    u32le(&mut d, size);
    u32le(&mut d, size);
    put(out, offset, &d)
}

fn unchanged(f: &SourceEntry, meta: &fs::Metadata) -> bool {
    !is_reparse(meta)
        && meta.is_file()
        && meta.len() == f.entry.size
        && meta.modified().ok() == f.modified
}

fn central_entry<W: Write>(
    out: &mut W,
    offset: &mut u64,
    name: &[u8],
    crc: u32,
    size: u32,
    local: u32,
) -> io::Result<()> {
    let mut h = Vec::with_capacity(46 + name.len());
    u32le(&mut h, 0x0201_4b50);
    u16le(&mut h, 20);
    u16le(&mut h, 20);
    u16le(&mut h, 0x0808);
    u16le(&mut h, 0);
    u16le(&mut h, 0);
    u16le(&mut h, 0x0021);
    u32le(&mut h, crc);
    u32le(&mut h, size);
    u32le(&mut h, size);
    u16le(&mut h, name.len() as u16);
    u16le(&mut h, 0);
    u16le(&mut h, 0);
    u16le(&mut h, 0);
    u16le(&mut h, 0);
    u32le(&mut h, 0);
    u32le(&mut h, local);
    h.extend_from_slice(name);
    put(out, offset, &h)
}

fn emit_bytes<W: Write>(
    out: &mut W,
    offset: &mut u64,
    name: &str,
    bytes: &[u8],
    central: &mut Vec<Central>,
) -> io::Result<()> {
    let name = name.as_bytes();
    let local = u32::try_from(*offset).map_err(|_| io::Error::other("ZIP32 offset overflow"))?;
    write_local_header(out, offset, name)?;
    put(out, offset, bytes)?;
    let size = u32::try_from(bytes.len()).map_err(|_| io::Error::other("ZIP32 entry too large"))?;
    let crc = !crc32_update(!0, bytes);
    write_descriptor(out, offset, crc, size)?;
    central.push(Central {
        name: name.to_vec(),
        crc,
        size,
        offset: local,
    });
    Ok(())
}

pub fn stream<W: Write>(out: &mut W, folder: &Folder) -> io::Result<u64> {
    let mut offset = 0u64;
    let mut central = Vec::with_capacity(folder.files.len());
    let mut failed = Vec::new();
    for source in &folder.files {
        #[cfg(windows)]
        let opened = {
            use std::os::windows::fs::OpenOptionsExt;
            use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
            std::fs::OpenOptions::new()
                .read(true)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
                .open(&source.path)
        };
        #[cfg(not(windows))]
        let opened = File::open(&source.path);
        let mut file = match opened {
            Ok(f) => f,
            Err(e) => {
                crate::log::line(
                    "kirim",
                    &format!("melewati file yang hilang: {} ({e})", source.path.display()),
                );
                failed.push(source.entry.name.clone());
                continue;
            }
        };
        let before = match file.metadata() {
            Ok(m)
                if unchanged(source, &m)
                    && final_path(&file, &source.path).is_some_and(|p| {
                        is_within(&folder.root_final, &p)
                            && path_key(&p) == path_key(&source.final_path)
                    }) =>
            {
                m
            }
            _ => {
                crate::log::line(
                    "kirim",
                    &format!("melewati file yang berubah: {}", source.path.display()),
                );
                failed.push(source.entry.name.clone());
                continue;
            }
        };
        let name = source.entry.name.as_bytes();
        let local = u32::try_from(offset).map_err(|_| io::Error::other("ZIP32 offset overflow"))?;
        write_local_header(out, &mut offset, name)?;
        let mut crc = !0u32;
        let mut size = 0u64;
        let mut buf = [0u8; 64 * 1024];
        let mut failed_read = false;
        loop {
            if size > source.entry.size {
                failed_read = true;
                break;
            }
            let max = (source.entry.size + 1 - size).min(buf.len() as u64) as usize;
            let n = match file.read(&mut buf[..max]) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) => {
                    crate::log::line(
                        "kirim",
                        &format!(
                            "baca file gagal; entri dilewati: {} ({e})",
                            source.path.display()
                        ),
                    );
                    failed_read = true;
                    break;
                }
            };
            put(out, &mut offset, &buf[..n])?;
            crc = crc32_update(crc, &buf[..n]);
            size = size.saturating_add(n as u64);
            if size > source.entry.size {
                failed_read = true;
                break;
            }
        }
        let after = file.metadata().ok();
        let stable = !failed_read
            && size == source.entry.size
            && after.as_ref().is_some_and(|m| unchanged(source, m))
            && before.len() == source.entry.size;
        let zip_size =
            u32::try_from(size).map_err(|_| io::Error::other("ZIP32 entry too large"))?;
        let crc = !crc;
        write_descriptor(out, &mut offset, crc, zip_size)?;
        if stable {
            central.push(Central {
                name: name.to_vec(),
                crc,
                size: zip_size,
                offset: local,
            });
        } else {
            crate::log::line(
                "kirim",
                &format!(
                    "entri berubah saat dibaca dan dilewati: {}",
                    source.path.display()
                ),
            );
            failed.push(source.entry.name.clone());
        }
    }
    if !failed.is_empty() {
        let mut note = format!("ARCHYT: {} file berubah, hilang, atau gagal dibaca saat ZIP dibuat dan sengaja dikecualikan. Daftar di bawah memuat paling banyak 200 nama; lihat archyt.log untuk rincian.\n", failed.len());
        for name in failed.iter().take(200) {
            note.push_str(name);
            note.push('\n');
            if note.len() > 512 * 1024 {
                break;
            }
        }
        let note_name = format!("{}/ARCHYT-INCOMPLETE.txt", folder.root_name);
        emit_bytes(out, &mut offset, &note_name, note.as_bytes(), &mut central)?;
    }
    let central_start = offset;
    for c in &central {
        central_entry(out, &mut offset, &c.name, c.crc, c.size, c.offset)?;
    }
    let central_size = u32::try_from(offset - central_start)
        .map_err(|_| io::Error::other("ZIP32 central directory overflow"))?;
    let central_start =
        u32::try_from(central_start).map_err(|_| io::Error::other("ZIP32 offset overflow"))?;
    let count =
        u16::try_from(central.len()).map_err(|_| io::Error::other("too many ZIP entries"))?;
    let mut end = Vec::with_capacity(22);
    u32le(&mut end, 0x0605_4b50);
    u16le(&mut end, 0);
    u16le(&mut end, 0);
    u16le(&mut end, count);
    u16le(&mut end, count);
    u32le(&mut end, central_size);
    u32le(&mut end, central_start);
    u16le(&mut end, 0);
    put(out, &mut offset, &end)?;
    Ok(offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn streams_a_valid_stored_zip_with_utf8_names() {
        let dir = std::env::temp_dir().join(format!("nacre-sendzip-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("子")).unwrap();
        fs::write(dir.join("子/記録.txt"), b"hello").unwrap();
        let folder = scan(&dir).unwrap();
        let mut zip = Cursor::new(Vec::new());
        let len = stream(&mut zip, &folder).unwrap();
        let bytes = zip.into_inner();
        assert_eq!(len as usize, bytes.len());
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        assert!(bytes
            .windows("子/記録.txt".len())
            .any(|w| w == "子/記録.txt".as_bytes()));
        assert!(bytes.windows(b"hello".len()).any(|w| w == b"hello"));
        assert!(bytes.windows(4).any(|w| w == b"PK\x05\x06"));
        if let Some(output) = std::env::var_os("NACRE_TEST_ZIP_OUT") {
            fs::write(output, &bytes).unwrap();
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn emits_valid_empty_zip() {
        let dir = std::env::temp_dir().join(format!("nacre-sendzip-empty-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let folder = scan(&dir).unwrap();
        let mut zip = Cursor::new(Vec::new());
        stream(&mut zip, &folder).unwrap();
        assert_eq!(&zip.into_inner()[..4], b"PK\x05\x06");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn skips_changed_source_and_adds_warning_entry() {
        let dir =
            std::env::temp_dir().join(format!("nacre-sendzip-changed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("item.txt");
        fs::write(&path, b"old").unwrap();
        let folder = scan(&dir).unwrap();
        fs::write(&path, b"changed-size").unwrap();
        let mut zip = Cursor::new(Vec::new());
        stream(&mut zip, &folder).unwrap();
        let bytes = zip.into_inner();
        let end = bytes.len() - 22;
        assert_eq!(u16::from_le_bytes([bytes[end + 10], bytes[end + 11]]), 1);
        assert!(bytes
            .windows(b"ARCHYT-INCOMPLETE.txt".len())
            .any(|w| w == b"ARCHYT-INCOMPLETE.txt"));
        if let Some(output) = std::env::var_os("NACRE_TEST_ZIP_OUT") {
            fs::write(output, &bytes).unwrap();
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
