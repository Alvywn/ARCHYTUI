use std::time::{Duration, Instant};
use windows::Data::Json::JsonObject;
use windows::Foundation::Uri;
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::Web::Http::HttpClient;
use windows::Web::Http::Filters::HttpBaseProtocolFilter;
use windows::Web::Http::HttpCompletionOption;
use windows_core::HSTRING;

const MAX_RESPONSE: u64 = 512 * 1024;
const TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Clone, Debug)]
pub struct LatestRelease {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub setup_asset: Option<String>,
    pub setup_url: Option<String>,
    pub setup_size: Option<u64>,
    pub checksums_url: Option<String>,
    pub signature_url: Option<String>,
}

const RELEASE_KEY_X: &str = "7cb4ca8a2d4df978ccdc20d5fb4b92cfa28492fa09100b50bea0e62827701c8d";
const RELEASE_KEY_Y: &str = "470ab7272326cd7bc049a657aec52cbda3b6bc97b8522faaf15e5443251291e6";

fn decode_hex_32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 { return None; }
    let mut bytes = [0u8; 32];
    for (i, pair) in text.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let hex = std::str::from_utf8(pair).ok()?;
        bytes[i] = u8::from_str_radix(hex, 16).ok()?;
    }
    Some(bytes)
}

pub fn sha256_hex(data: &[u8]) -> Option<String> {
    let digest = sha256_bytes(data)?;
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn verify_release_signature(data: &[u8], signature: &[u8]) -> bool {
    let (Some(x), Some(y)) = (decode_hex_32(RELEASE_KEY_X), decode_hex_32(RELEASE_KEY_Y)) else { return false };
    verify_signature_with_key(data, signature, &x, &y)
}

fn verify_signature_with_key(data: &[u8], signature: &[u8], x: &[u8; 32], y: &[u8; 32]) -> bool {
    use windows::Win32::Security::Cryptography::*;
    use windows::Win32::Foundation::NTSTATUS;
    if signature.len() != 64 { return false; }
    let Some(hash) = sha256_bytes(data) else { return false };
    let mut alg = BCRYPT_ALG_HANDLE::default();
    // SAFETY: CNG receives a writable handle output and a static documented ECDSA P-256 algorithm id.
    let opened: NTSTATUS = unsafe { BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_ECDSA_P256_ALGORITHM, None, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0)) };
    if opened.0 != 0 { return false; }
    let mut blob = Vec::with_capacity(72);
    blob.extend_from_slice(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend_from_slice(&32u32.to_le_bytes());
    blob.extend_from_slice(x);
    blob.extend_from_slice(y);
    let mut key = BCRYPT_KEY_HANDLE::default();
    // SAFETY: blob is a correctly sized BCRYPT_ECCKEY_BLOB followed by 32-byte big-endian P-256 X and Y coordinates.
    let imported: NTSTATUS = unsafe { BCryptImportKeyPair(alg, None, BCRYPT_ECCPUBLIC_BLOB, &mut key, &blob, 0) };
    if imported.0 != 0 {
        // SAFETY: alg is a valid provider handle returned above.
        let _ = unsafe { BCryptCloseAlgorithmProvider(alg, 0) };
        return false;
    }
    // SAFETY: key is a valid imported CNG key; hash and signature use the documented digest and IEEE P1363 format.
    let verified: NTSTATUS = unsafe { BCryptVerifySignature(key, None, &hash, signature, BCRYPT_FLAGS(0)) };
    // SAFETY: key and alg are valid handles returned by the CNG calls above.
    let _ = unsafe { BCryptDestroyKey(key) };
    // SAFETY: alg is a valid provider handle returned above.
    let _ = unsafe { BCryptCloseAlgorithmProvider(alg, 0) };
    verified.0 == 0
}

fn sha256_bytes(data: &[u8]) -> Option<[u8; 32]> {
    use windows::Win32::Security::Cryptography::*;
    use windows::Win32::Foundation::NTSTATUS;
    let mut alg = BCRYPT_ALG_HANDLE::default();
    // SAFETY: CNG receives a writable handle output and a static documented SHA-256 algorithm id.
    let opened: NTSTATUS = unsafe { BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_SHA256_ALGORITHM, None, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0)) };
    if opened.0 != 0 { return None; }
    let mut digest = [0u8; 32];
    // SAFETY: Handles were initialized by CNG; data and digest slices remain valid for the synchronous hash call.
    let status = unsafe { BCryptHash(alg, None, data, &mut digest) };
    // SAFETY: alg is a valid provider handle returned by BCryptOpenAlgorithmProvider.
    let _ = unsafe { BCryptCloseAlgorithmProvider(alg, 0) };
    (status.0 == 0).then_some(digest)
}

fn finish(status: impl Fn() -> Option<i32>, cancel: impl Fn(), limit: Duration) -> bool {
    let start = Instant::now();
    loop {
        match status() { Some(1) => return true, Some(0) => {}, _ => return false }
        if start.elapsed() >= limit { cancel(); return false; }
        std::thread::sleep(Duration::from_millis(35));
    }
}

fn get(url: &str) -> Option<(i32, String)> {
    let deadline = Instant::now() + TIMEOUT;
    let client = HttpClient::new().ok()?;
    if let Ok(headers) = client.DefaultRequestHeaders() {
        if let Ok(ua) = headers.UserAgent() { let _ = ua.TryParseAdd(&HSTRING::from(concat!("ARCHYT/", env!("CARGO_PKG_VERSION")))); }
        let _ = headers.TryAppendWithoutValidation(&HSTRING::from("Accept"), &HSTRING::from("application/vnd.github+json"));
    }
    let op = client.GetAsync(&Uri::CreateUri(&HSTRING::from(url)).ok()?).ok()?;
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() || !finish(|| op.Status().ok().map(|s| s.0), || drop(op.Cancel()), left) { return None; }
    let response = op.GetResults().ok()?;
    let status = response.StatusCode().ok()?.0;
    let content = response.Content().ok()?;
    if let Ok(headers) = content.Headers() {
        if headers.ContentLength().ok()?.Value().ok().is_some_and(|n| n > MAX_RESPONSE) { return None; }
    }
    let stream_op = content.ReadAsInputStreamAsync().ok()?;
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() || !finish(|| stream_op.Status().ok().map(|s| s.0), || drop(stream_op.Cancel()), left) { return None; }
    let stream = stream_op.GetResults().ok()?;
    let mut raw = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() { return None; }
        let cap = 16 * 1024;
        let buf = Buffer::Create(cap).ok()?;
        let read = stream.ReadAsync(&buf, cap, InputStreamOptions::Partial).ok()?;
        if !finish(|| read.Status().ok().map(|s| s.0), || drop(read.Cancel()), left) { return None; }
        let got = read.GetResults().ok()?;
        let len = got.Length().ok()? as usize;
        if len == 0 { break; }
        if raw.len().saturating_add(len) as u64 > MAX_RESPONSE { return None; }
        let reader = DataReader::FromBuffer(&got).ok()?;
        let mut chunk = vec![0; len];
        reader.ReadBytes(&mut chunk).ok()?;
        raw.extend_from_slice(&chunk);
    }
    Some((status, String::from_utf8(raw).ok()?))
}

pub fn latest_release() -> Option<LatestRelease> {
    let endpoint = format!("https://api.github.com/repos/{}/{}/releases/latest", nacre_core::update::GITHUB_OWNER, nacre_core::update::GITHUB_REPO);
    let (status, body) = get(&endpoint)?;
    if status != 200 { return None; }
    let obj = JsonObject::Parse(&HSTRING::from(body)).ok()?;
    if obj.GetNamedBoolean(&HSTRING::from("draft")).ok()? || obj.GetNamedBoolean(&HSTRING::from("prerelease")).ok()? { return None; }
    let version = obj.GetNamedString(&HSTRING::from("tag_name")).ok()?.to_string();
    let url = obj.GetNamedString(&HSTRING::from("html_url")).ok()?.to_string();
    if !nacre_core::update::valid_release_url(&url, nacre_core::update::GITHUB_OWNER, nacre_core::update::GITHUB_REPO) { return None; }
    let notes = obj.GetNamedString(&HSTRING::from("body")).map(|s| s.to_string()).unwrap_or_default();
    let names = obj.GetNamedArray(&HSTRING::from("assets")).ok()?;
    let mut setup = None;
    let mut sums = None;
    let mut signature = None;
    for i in 0..names.Size().ok()? {
        let Ok(asset) = names.GetObjectAt(i) else { continue };
        let (Ok(name), Ok(download_url), Ok(size)) = (
            asset.GetNamedString(&HSTRING::from("name")),
            asset.GetNamedString(&HSTRING::from("browser_download_url")),
            asset.GetNamedNumber(&HSTRING::from("size")),
        ) else { continue };
        let name = name.to_string();
        let download_url = download_url.to_string();
        if !nacre_core::update::allowed_release_url(&download_url) || size <= 0.0 || size.fract() != 0.0 { continue; }
        let size = size as u64;
        if nacre_core::update::choose_setup_asset(std::slice::from_ref(&name), &version).is_some() {
            setup = Some((name, download_url, size));
        } else if name == "SHA256SUMS.txt" {
            sums = Some(download_url);
        } else if name == "SHA256SUMS.txt.sig" {
            signature = Some(download_url);
        }
    }
    let (setup_asset, setup_url, setup_size) = setup.map(|(n, u, s)| (Some(n), Some(u), Some(s))).unwrap_or((None,None,None));
    Some(LatestRelease {
        version,
        notes: nacre_core::update::sanitize_release_notes(&notes, 600),
        url,
        setup_asset,
        setup_url,
        setup_size,
        checksums_url: sums,
        signature_url: signature,
    })
}

fn strict_client() -> windows::core::Result<(HttpClient, HttpBaseProtocolFilter)> {
    let filter = HttpBaseProtocolFilter::new()?;
    filter.SetAllowAutoRedirect(false)?;
    filter.SetAllowUI(false)?;
    let client = HttpClient::Create(&filter)?;
    if let Ok(headers) = client.DefaultRequestHeaders() {
        if let Ok(agent) = headers.UserAgent() { let _ = agent.TryParseAdd(&HSTRING::from(concat!("ARCHYT/", env!("CARGO_PKG_VERSION")))); }
    }
    Ok((client, filter))
}

fn wait_cancellable(
    status: impl Fn() -> Option<i32>,
    cancel_operation: impl Fn(),
    deadline: Instant,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    loop {
        if cancelled.load(std::sync::atomic::Ordering::Acquire) {
            cancel_operation();
            return Err("Dibatalkan".into());
        }
        match status() {
            Some(1) => return Ok(()),
            Some(0) => {},
            _ => return Err("Permintaan unduhan gagal".into()),
        }
        if Instant::now() >= deadline {
            cancel_operation();
            return Err("Waktu unduhan habis".into());
        }
        std::thread::sleep(Duration::from_millis(35));
    }
}

fn strict_response(
    client: &HttpClient,
    url: &str,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<windows::Web::Http::HttpResponseMessage, String> {
    let mut current = url.to_string();
    for hop in 0..=5 {
        if !nacre_core::update::allowed_release_url(&current) { return Err("Host unduhan tidak diizinkan".into()); }
        let uri = Uri::CreateUri(&HSTRING::from(&current)).map_err(|_| "URL unduhan tidak valid")?;
        let op = client.GetWithOptionAsync(&uri, HttpCompletionOption::ResponseHeadersRead).map_err(|_| "Tidak dapat memulai unduhan")?;
        let deadline = Instant::now() + Duration::from_secs(600);
        wait_cancellable(|| op.Status().ok().map(|s| s.0), || drop(op.Cancel()), deadline, cancelled)?;
        let response = op.GetResults().map_err(|_| "Respons unduhan tidak tersedia")?;
        let status = response.StatusCode().map_err(|_| "Status unduhan tidak tersedia")?.0;
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if hop == 5 { let _ = response.Close(); return Err("Terlalu banyak redirect".into()); }
            let location = response.Headers().and_then(|h| h.Location()).and_then(|u| u.ToString()).map_err(|_| "Redirect tidak memiliki tujuan yang valid")?.to_string();
            let _ = response.Close();
            if !nacre_core::update::redirect_allowed(&location) { return Err("Redirect menuju host yang tidak diizinkan".into()); }
            current = location;
            continue;
        }
        if status != 200 { let _ = response.Close(); return Err(format!("Server unduhan menolak permintaan ({status})")); }
        return Ok(response);
    }
    Err("Terlalu banyak redirect".into())
}

fn response_bytes(
    response: &windows::Web::Http::HttpResponseMessage,
    limit: u64,
    cancelled: &std::sync::atomic::AtomicBool,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, String> {
    let content = response.Content().map_err(|_| "Konten unduhan kosong")?;
    let total = content.Headers().ok().and_then(|h| h.ContentLength().ok()).and_then(|v| v.Value().ok());
    if total.is_some_and(|n| n == 0 || n > limit) { return Err("Ukuran unduhan di luar batas".into()); }
    let op = content.ReadAsInputStreamAsync().map_err(|_| "Stream unduhan tidak tersedia")?;
    wait_cancellable(|| op.Status().ok().map(|s| s.0), || drop(op.Cancel()), Instant::now() + Duration::from_secs(30), cancelled)?;
    let stream = op.GetResults().map_err(|_| "Stream unduhan gagal dibuka")?;
    let mut bytes = Vec::new();
    loop {
        let buffer = Buffer::Create(64 * 1024).map_err(|_| "Buffer unduhan gagal dibuat")?;
        let read = stream.ReadAsync(&buffer, 64 * 1024, InputStreamOptions::Partial).map_err(|_| "Pembacaan unduhan gagal")?;
        wait_cancellable(|| read.Status().ok().map(|s| s.0), || drop(read.Cancel()), Instant::now() + Duration::from_secs(30), cancelled)?;
        let chunk = read.GetResults().map_err(|_| "Pembacaan unduhan gagal")?;
        let len = chunk.Length().map_err(|_| "Ukuran potongan tidak tersedia")? as usize;
        if len == 0 { break; }
        if bytes.len().saturating_add(len) as u64 > limit { return Err("Unduhan melewati batas ukuran".into()); }
        let reader = DataReader::FromBuffer(&chunk).map_err(|_| "Potongan unduhan tidak valid")?;
        let mut data = vec![0; len];
        reader.ReadBytes(&mut data).map_err(|_| "Potongan unduhan tidak dapat dibaca")?;
        bytes.extend_from_slice(&data);
        progress(bytes.len() as u64, total);
    }
    if bytes.is_empty() { return Err("Server mengirim berkas kosong".into()); }
    Ok(bytes)
}

pub fn download_asset(
    url: &str,
    destination: &std::path::Path,
    limit: u64,
    cancelled: &std::sync::atomic::AtomicBool,
    progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    if !nacre_core::update::allowed_release_url(url) { return Err("Host unduhan tidak diizinkan".into()); }
    let (client, filter) = strict_client().map_err(|_| "Klien HTTPS gagal dibuat")?;
    let result = (|| {
        let response = strict_response(&client, url, cancelled)?;
        let bytes = response_bytes(&response, limit, cancelled, progress);
        let _ = response.Close();
        let bytes = bytes?;
        if bytes.len() as u64 > limit { return Err("Unduhan melewati batas ukuran".into()); }
        std::fs::write(destination, bytes).map_err(|_| "Berkas unduhan tidak dapat disimpan".into())
    })();
    let _ = client.Close();
    let _ = filter.Close();
    result
}

pub fn sha256_file(path: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    sha256_hex(&bytes)
}

pub fn is_installed_instance() -> bool {
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(|p| p.join("unins000.exe"))).is_some_and(|uninstaller| uninstaller.is_file())
}

pub fn update_directory() -> Result<std::path::PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("Folder data lokal tidak tersedia")?;
    let root = std::path::PathBuf::from(local).canonicalize().map_err(|_| "Folder data lokal tidak valid")?;
    if !root.is_absolute() { return Err("Folder data lokal harus berupa path absolut".into()); }
    let archyt = root.join("ARCHYT");
    std::fs::create_dir_all(&archyt).map_err(|_| "Folder update tidak dapat dibuat")?;
    let canonical_archyt = archyt.canonicalize().map_err(|_| "Folder update tidak valid")?;
    if !canonical_archyt.starts_with(&root) { return Err("Folder update berada di luar data lokal".into()); }
    let update = canonical_archyt.join("update");
    std::fs::create_dir_all(&update).map_err(|_| "Folder update tidak dapat dibuat")?;
    let canonical_update = update.canonicalize().map_err(|_| "Folder update tidak valid")?;
    if !canonical_update.starts_with(&canonical_archyt) { return Err("Folder update berada di luar lokasi ARCHYT".into()); }
    Ok(canonical_update)
}

pub fn cleanup_update_files() {
    let Ok(dir) = update_directory() else { return };
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if (name.starts_with("ARCHYT-update-") && matches!(path.extension().and_then(|x| x.to_str()), Some("exe" | "part")))
            || matches!(name, "SHA256SUMS.txt.part" | "SHA256SUMS.txt.sig.part") {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cng_verifies_fixed_p256_signature_and_rejects_tampering_or_wrong_key() {
        let data = b"ARCHYT update verifier test vector v1";
        let signature = nacre_core::update::parse_signature_hex(b"d011bc69b864e34ea914cf38567690d9d7ee626294c94656a3524fab9ba13962fd6da95d6c254a3b7e5783342c3c313824a0779fd3dec6d3fe6d95bd024fc3dd").unwrap();
        assert!(verify_release_signature(data, &signature));
        assert!(!verify_release_signature(b"ARCHYT update verifier test vector v2", &signature));
        let wrong_x = decode_hex_32("02dd5920ae1c8e736c83f67e23d4c7c9a5b7177aa1b4f417b4c8db973ff5979f").unwrap();
        let wrong_y = decode_hex_32("a876e464e2238c10d95cc35ce29154adc547f3ac82b11b958e3709d457cc05a4").unwrap();
        assert!(!verify_signature_with_key(data, &signature, &wrong_x, &wrong_y));
    }

    #[test]
    fn cng_sha256_matches_known_vector() {
        assert_eq!(sha256_hex(b"abc").as_deref(), Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"));
        let original = sha256_hex(b"ARCHYT-Setup-test.exe").unwrap();
        let changed = sha256_hex(b"ARCHYT-Setup-test.exf").unwrap();
        assert!(!nacre_core::update::hash_matches(&original, &changed));
    }
}
