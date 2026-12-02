use std::time::{Duration, Instant};
use windows::Data::Json::JsonObject;
use windows::Foundation::Uri;
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::Web::Http::HttpClient;
use windows_core::HSTRING;

const MAX_RESPONSE: u64 = 512 * 1024;
const TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Clone, Debug)]
pub struct LatestRelease {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub setup_asset: Option<String>,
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
    let mut asset_names = Vec::new();
    for i in 0..names.Size().ok()? { if let Ok(a) = names.GetObjectAt(i) { if let Ok(n) = a.GetNamedString(&HSTRING::from("name")) { asset_names.push(n.to_string()); } } }
    let setup_asset = nacre_core::update::choose_setup_asset(&asset_names, &version).map(str::to_string);
    Some(LatestRelease { version, notes: nacre_core::update::sanitize_release_notes(&notes, 600), url, setup_asset })
}
