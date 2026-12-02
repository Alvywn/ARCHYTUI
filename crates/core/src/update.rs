use std::cmp::Ordering;

pub const GITHUB_OWNER: &str = "Alvywn";
pub const GITHUB_REPO: &str = "ARCHYTUI";
pub const MAX_INSTALLER_BYTES: u64 = 100 * 1024 * 1024;
pub const MAX_CHECKSUMS_BYTES: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    core: Vec<u64>,
    prerelease: Vec<Identifier>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Identifier {
    Number(u64),
    Text(String),
}

impl Version {
    pub fn parse(input: &str) -> Option<Self> {
        let raw = input.trim().strip_prefix(['v', 'V']).unwrap_or(input.trim());
        if raw.is_empty() || raw.len() > 96 { return None; }
        let no_build = raw.split_once('+').map(|(v, b)| {
            (!b.is_empty() && b.split('.').all(valid_ident)).then_some(v)
        }).unwrap_or(Some(raw))?;
        let (core, pre) = no_build.split_once('-').unwrap_or((no_build, ""));
        if no_build.ends_with('-') { return None; }
        let parts: Vec<_> = core.split('.').collect();
        if parts.is_empty() || parts.len() > 4 || parts.iter().any(|p| !valid_number(p)) { return None; }
        let core = parts.iter().map(|p| p.parse::<u64>().ok()).collect::<Option<Vec<_>>>()?;
        let prerelease = if pre.is_empty() { Vec::new() } else {
            if !pre.split('.').all(|p| valid_ident(p) && !(p.len() > 1 && p.starts_with('0') && p.bytes().all(|b| b.is_ascii_digit()))) { return None; }
            pre.split('.').map(|p| if p.bytes().all(|b| b.is_ascii_digit()) { p.parse().ok().map(Identifier::Number) } else { Some(Identifier::Text(p.to_string())) }).collect::<Option<Vec<_>>>()?
        };
        Some(Self { core, prerelease })
    }

    pub fn is_newer_than(&self, current: &Self) -> bool { self > current }
}

fn valid_ident(s: &str) -> bool { !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') }
fn valid_number(s: &str) -> bool { !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && !(s.len() > 1 && s.starts_with('0')) }

impl PartialOrd for Version { fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) } }
impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let n = self.core.len().max(other.core.len());
        for i in 0..n {
            match self.core.get(i).copied().unwrap_or(0).cmp(&other.core.get(i).copied().unwrap_or(0)) {
                Ordering::Equal => {}, x => return x,
            }
        }
        match (self.prerelease.is_empty(), other.prerelease.is_empty()) {
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ => {
                for (a,b) in self.prerelease.iter().zip(&other.prerelease) {
                    let c = match (a,b) {
                        (Identifier::Number(x),Identifier::Number(y)) => x.cmp(y),
                        (Identifier::Number(_),Identifier::Text(_)) => Ordering::Less,
                        (Identifier::Text(_),Identifier::Number(_)) => Ordering::Greater,
                        (Identifier::Text(x),Identifier::Text(y)) => x.cmp(y),
                    };
                    if c != Ordering::Equal { return c; }
                }
                self.prerelease.len().cmp(&other.prerelease.len())
            }
        }
    }
}

pub const CHECK_INTERVAL_SECS: u64 = 24 * 60 * 60;
pub fn check_due(now: u64, last: u64) -> bool { last == 0 || now.saturating_sub(last) >= CHECK_INTERVAL_SECS }
pub fn should_check(now: u64, last: u64, opted_in: bool, safe_mode: bool, manual: bool) -> bool {
    !safe_mode && (manual || (opted_in && check_due(now, last)))
}

pub fn should_notify(candidate: &str, current: &str, skipped: &str) -> bool {
    skipped != candidate && Version::parse(candidate).zip(Version::parse(current)).is_some_and(|(n, c)| n.is_newer_than(&c))
}

pub fn choose_setup_asset<'a>(names: &'a [String], version: &str) -> Option<&'a str> {
    let v = Version::parse(version)?;
    let expected = format!("ARCHYT-Setup-{}.exe", version.trim().trim_start_matches(['v','V']));
    let _ = v;
    names.iter().find(|n| n.as_str() == expected).map(String::as_str)
}

pub fn allowed_release_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    if rest.contains(['\\', '#', '@']) || rest.bytes().any(|b| b.is_ascii_whitespace() || b.is_ascii_control()) { return false; }
    let authority = rest.split('/').next().unwrap_or("");
    let host = authority.strip_suffix(":443").unwrap_or(authority);
    matches!(host.to_ascii_lowercase().as_str(), "github.com" | "objects.githubusercontent.com" | "release-assets.githubusercontent.com")
        && !host.is_empty()
        && (authority == host || authority == format!("{host}:443"))
        && rest[authority.len()..].starts_with('/')
}

pub fn redirect_allowed(location: &str) -> bool { allowed_release_url(location) }

pub fn expected_checksum(sums: &[u8], filename: &str) -> Option<String> {
    if sums.len() > MAX_CHECKSUMS_BYTES || filename.is_empty() || filename.contains(['/', '\\']) || filename == "." || filename == ".." { return None; }
    let text = std::str::from_utf8(sums).ok()?;
    let mut found = None;
    for line in text.lines() {
        let (hash, name) = line.split_once("  ").or_else(|| line.split_once(" *"))?;
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) || name.contains(['/', '\\']) || name.is_empty() { return None; }
        if name == filename {
            if found.is_some() { return None; }
            found = Some(hash.to_ascii_lowercase());
        }
    }
    found
}

pub fn hash_matches(expected: &str, actual: &str) -> bool {
    expected.len() == 64 && actual.len() == 64
        && expected.bytes().all(|b| b.is_ascii_hexdigit())
        && actual.bytes().all(|b| b.is_ascii_hexdigit())
        && expected.eq_ignore_ascii_case(actual)
}

pub fn parse_signature_hex(text: &[u8]) -> Option<[u8; 64]> {
    let text = std::str::from_utf8(text).ok()?;
    let value = text.strip_suffix("\r\n").or_else(|| text.strip_suffix('\n')).unwrap_or(text);
    if value.len() != 128 || !value.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let mut signature = [0u8; 64];
    for (i, pair) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        signature[i] = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(signature)
}

pub fn installer_size_allowed(size: u64) -> bool { size > 0 && size <= MAX_INSTALLER_BYTES }

pub fn sanitize_release_notes(text: &str, max_chars: usize) -> String {
    text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).take(max_chars).collect()
}

pub fn valid_release_url(url: &str, owner: &str, repo: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://github.com/") else { return false };
    let path = rest.split(['?', '#']).next().unwrap_or("");
    let mut parts = path.split('/');
    parts.next() == Some(owner) && parts.next() == Some(repo) && parts.next() == Some("releases") && parts.next() == Some("tag") && parts.next().is_some_and(|t| !t.is_empty()) && parts.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn parses_versions_and_build_metadata() {
        assert_eq!(Version::parse("v0.4.1+abc"), Version::parse("0.4.1"));
        assert!(Version::parse("0.5.0-rc1").unwrap() > Version::parse("0.5.0-beta.9").unwrap());
        for bad in ["", "garbage", "1..2", "1.2.-rc", "1.2.3+", "1.2.3/evil", "1.2.3.4.5", "01.2.3", "1.2.3-01"] { assert!(Version::parse(bad).is_none(), "{bad}"); }
    }
    #[test] fn compares_stable_and_numeric_components() {
        assert!(Version::parse("0.5.0").unwrap() > Version::parse("0.5.0-rc1").unwrap());
        assert!(Version::parse("0.10.0").unwrap() > Version::parse("0.9.99").unwrap());
        assert!(!Version::parse("0.4.1").unwrap().is_newer_than(&Version::parse("0.4.1").unwrap()));
    }
    #[test] fn throttle_uses_injected_time_and_consent() {
        assert!(should_check(10_000, 0, true, false, false));
        assert!(!should_check(10_000, 0, false, false, false));
        assert!(!should_check(10_000, 0, true, true, true));
        assert!(!check_due(100, 99));
        assert!(check_due(86_500, 100));
        assert!(should_check(101, 100, true, false, true));
    }
    #[test] fn exact_setup_name_only() {
        let names = ["ARCHYT-Setup-0.5.0.exe".to_string(), "ARCHYT-Setup-0.5.0.exe.exe".to_string(), "setup.exe".to_string()];
        assert_eq!(choose_setup_asset(&names, "v0.5.0"), Some("ARCHYT-Setup-0.5.0.exe"));
        assert_eq!(choose_setup_asset(&names, "0.5.1"), None);
    }
    #[test] fn skipped_release_is_suppressed_until_another_version() {
        assert!(!should_notify("v0.5.0", "0.4.1", "v0.5.0"));
        assert!(should_notify("v0.5.1", "0.4.1", "v0.5.0"));
        assert!(!should_notify("0.4.1", "0.4.1", ""));
        assert!(!should_notify("garbage", "0.4.1", ""));
    }
    #[test] fn notes_are_plain_bounded_text_and_url_is_exact_host() {
        assert_eq!(sanitize_release_notes("abc\u{1b}<b>x</b>", 5), "abc<b");
        assert!(valid_release_url("https://github.com/Alvywn/ARCHYTUI/releases/tag/v1", "Alvywn", "ARCHYTUI"));
        for u in ["http://github.com/Alvywn/ARCHYTUI/releases/tag/v1", "https://github.com.evil/Alvywn/ARCHYTUI/releases/tag/v1", "https://github.com/Alvywn/OTHER/releases/tag/v1", "https://github.com/Alvywn/ARCHYTUI/releases/latest"] { assert!(!valid_release_url(u,"Alvywn","ARCHYTUI")); }
    }
    #[test] fn release_download_hosts_and_redirects_are_exact_and_https_only() {
        for url in ["https://github.com/Alvywn/ARCHYTUI/releases/download/v1/ARCHYT-Setup-1.exe", "https://objects.githubusercontent.com/release/abc?sig=1", "https://release-assets.githubusercontent.com/file"] {
            assert!(allowed_release_url(url));
            assert!(redirect_allowed(url));
        }
        for url in ["http://github.com/file", "https://github.com.evil/file", "https://evilgithub.com/file", "https://user@github.com/file", "https://github.com:444/file", "https://github.com\\evil/file", "https://github.com/file#fragment"] {
            assert!(!allowed_release_url(url), "{url}");
            assert!(!redirect_allowed(url), "{url}");
        }
    }
    #[test] fn checksum_parser_requires_unique_safe_expected_entry() {
        let sums = b"aabbcc0000000000000000000000000000000000000000000000000000000000  ARCHYT-Setup-1.exe\n";
        let expected = expected_checksum(sums, "ARCHYT-Setup-1.exe").unwrap();
        assert!(hash_matches(&expected, &expected.to_uppercase()));
        assert!(!hash_matches(&expected, &format!("{}1", &expected[..63])));
        assert!(expected_checksum(sums, "other.exe").is_none());
        assert!(expected_checksum(b"bad  ../ARCHYT-Setup-1.exe\n", "ARCHYT-Setup-1.exe").is_none());
        assert!(expected_checksum(b"aabbcc0000000000000000000000000000000000000000000000000000000000  ARCHYT-Setup-1.exe\naabbcc0000000000000000000000000000000000000000000000000000000000  ARCHYT-Setup-1.exe", "ARCHYT-Setup-1.exe").is_none());
        assert!(expected_checksum(&vec![b'a'; MAX_CHECKSUMS_BYTES + 1], "ARCHYT-Setup-1.exe").is_none());
    }
    #[test] fn installer_size_has_hard_limit() {
        assert!(installer_size_allowed(1));
        assert!(installer_size_allowed(MAX_INSTALLER_BYTES));
        assert!(!installer_size_allowed(MAX_INSTALLER_BYTES + 1));
        assert!(!installer_size_allowed(0));
    }
    #[test] fn signature_text_is_exact_hex_with_optional_newline() {
        let hex = "ab".repeat(64);
        assert_eq!(parse_signature_hex(hex.as_bytes()).unwrap()[0], 0xab);
        assert!(parse_signature_hex(format!("{hex}\n").as_bytes()).is_some());
        assert!(parse_signature_hex(format!("{hex}extra").as_bytes()).is_none());
        assert!(parse_signature_hex(format!("{}zz", &hex[..126]).as_bytes()).is_none());
    }
}
