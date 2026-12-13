use std::time::{Duration, Instant};
use windows::Data::Json::JsonObject;
use windows::Foundation::Uri;
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::Web::Http::Filters::HttpBaseProtocolFilter;
use windows::Web::Http::HttpClient;
use windows_core::HSTRING;

const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_RESPONSE: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Snapshot {
    pub temperature: f64,
    pub code: u16,
}

fn finish(status: impl Fn() -> Option<i32>, cancel: impl Fn(), limit: Duration) -> bool {
    let start = Instant::now();
    loop {
        if crate::gamemode::background_paused() { cancel(); return false; }
        match status() {
            Some(1) => return true,
            Some(0) => {}
            _ => return false,
        }
        if start.elapsed() >= limit {
            cancel();
            return false;
        }
        std::thread::sleep(Duration::from_millis(35));
    }
}

pub fn fetch(latitude: f64, longitude: f64, fahrenheit: bool) -> Option<Snapshot> {
    if crate::gamemode::background_paused() { return None; }
    if !nacre_core::widget_data::valid_coordinates(latitude, longitude) {
        return None;
    }
    let unit = if fahrenheit { "fahrenheit" } else { "celsius" };
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={latitude:.4}&longitude={longitude:.4}&current=temperature_2m,weather_code&temperature_unit={unit}&timezone=auto"
    );
    let deadline = Instant::now() + TIMEOUT;
    let filter = HttpBaseProtocolFilter::new().ok()?;
    filter.SetAllowAutoRedirect(false).ok()?;
    filter.SetAllowUI(false).ok()?;
    let client = HttpClient::Create(&filter).ok()?;
    let op = client
        .GetAsync(&Uri::CreateUri(&HSTRING::from(url)).ok()?)
        .ok()?;
    if !finish(
        || op.Status().ok().map(|status| status.0),
        || drop(op.Cancel()),
        deadline.saturating_duration_since(Instant::now()),
    ) {
        return None;
    }
    let response = op.GetResults().ok()?;
    if response.StatusCode().ok()?.0 != 200 {
        return None;
    }
    let content = response.Content().ok()?;
    if let Ok(headers) = content.Headers() {
        if let Ok(length) = headers.ContentLength() {
            if length.Value().ok().is_some_and(|n| n > MAX_RESPONSE as u64) {
                return None;
            }
        }
    }
    let stream_op = content.ReadAsInputStreamAsync().ok()?;
    if !finish(
        || stream_op.Status().ok().map(|status| status.0),
        || drop(stream_op.Cancel()),
        deadline.saturating_duration_since(Instant::now()),
    ) {
        return None;
    }
    let stream = stream_op.GetResults().ok()?;
    let mut raw = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        let cap = 4096;
        let buffer = Buffer::Create(cap).ok()?;
        let read = stream
            .ReadAsync(&buffer, cap, InputStreamOptions::Partial)
            .ok()?;
        if !finish(
            || read.Status().ok().map(|status| status.0),
            || drop(read.Cancel()),
            remaining,
        ) {
            return None;
        }
        let result = read.GetResults().ok()?;
        let len = result.Length().ok()? as usize;
        if len == 0 {
            break;
        }
        if raw.len().saturating_add(len) > MAX_RESPONSE {
            return None;
        }
        let reader = DataReader::FromBuffer(&result).ok()?;
        let mut chunk = vec![0; len];
        reader.ReadBytes(&mut chunk).ok()?;
        raw.extend_from_slice(&chunk);
    }
    let body = String::from_utf8(raw).ok()?;
    let root = JsonObject::Parse(&HSTRING::from(body)).ok()?;
    let current = root.GetNamedObject(&HSTRING::from("current")).ok()?;
    let temperature = current
        .GetNamedNumber(&HSTRING::from("temperature_2m"))
        .ok()?;
    let code = current
        .GetNamedNumber(&HSTRING::from("weather_code"))
        .ok()?;
    if !temperature.is_finite()
        || !code.is_finite()
        || !(0.0..=99.0).contains(&code)
        || code.fract() != 0.0
    {
        return None;
    }
    Some(Snapshot {
        temperature,
        code: code as u16,
    })
}
