pub const KEEP_SECS: i64 = 8 * 3600;
pub const MAX_ITEMS: usize = 100;
pub const MAX_CHARS: usize = 4000;
pub const MAX_IMAGE_ITEMS: usize = 10;
pub const MAX_IMAGE_BYTES: usize = 4 * 1024 * 1024;
pub const PREVIEW_EDGE: usize = 128;
pub const PREVIEW_BYTES: usize = PREVIEW_EDGE * PREVIEW_EDGE * 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub at: i64,
    pub text: String,
    pub pinned: bool,
}

pub fn push(history: &mut Vec<Entry>, text: &str, now: i64) {
    let text = text.trim_end_matches(['\r', '\n', '\0']);
    if text.trim().is_empty() {
        return;
    }
    let text: String = text.chars().take(MAX_CHARS).collect();
    let pinned = history.iter().any(|e| e.text == text && e.pinned);
    history.retain(|e| e.text != text && (e.pinned || now - e.at <= KEEP_SECS));
    if history.len() >= MAX_ITEMS {
        let Some(oldest_unpinned) = history.iter().rposition(|e| !e.pinned) else {
            return;
        };
        history.remove(oldest_unpinned);
    }
    history.insert(0, Entry { at: now, text, pinned });
}

pub fn prune(history: &mut Vec<Entry>, now: i64) {
    history.retain(|e| e.pinned || now - e.at <= KEEP_SECS);
}

pub fn toggle_pin(history: &mut [Entry], text: &str) -> Option<bool> {
    let entry = history.iter_mut().find(|e| e.text == text)?;
    entry.pinned = !entry.pinned;
    Some(entry.pinned)
}

pub fn filtered_indices(history: &[Entry], query: &str) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    let mut matches: Vec<usize> = history
        .iter()
        .enumerate()
        .filter(|(_, e)| needle.is_empty() || e.text.to_lowercase().contains(&needle))
        .map(|(i, _)| i)
        .collect();
    matches.sort_by(|&a, &b| {
        history[b]
            .pinned
            .cmp(&history[a].pinned)
            .then(history[b].at.cmp(&history[a].at))
    });
    matches
}

/// Encodes only pinned text. Length-prefixing preserves arbitrary newlines safely.
pub fn encode_pins(history: &[Entry]) -> Vec<u8> {
    let mut out = Vec::new();
    for entry in history.iter().filter(|e| e.pinned) {
        let bytes = entry.text.as_bytes();
        out.extend_from_slice(bytes.len().to_string().as_bytes());
        out.push(b':');
        out.extend_from_slice(bytes);
        out.push(b'\n');
    }
    out
}

pub fn decode_pins(bytes: &[u8], now: i64) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() && entries.len() < MAX_ITEMS {
        let Some(colon) = rest.iter().position(|b| *b == b':') else { break };
        let Ok(len) = std::str::from_utf8(&rest[..colon]).unwrap_or("").parse::<usize>() else { break };
        let start = colon + 1;
        let Some(end) = start.checked_add(len) else { break };
        if end >= rest.len() || rest[end] != b'\n' || len > MAX_CHARS * 4 {
            break;
        }
        if let Ok(text) = std::str::from_utf8(&rest[start..end]) {
            if !text.trim().is_empty() && !entries.iter().any(|e: &Entry| e.text == text) {
                entries.push(Entry { at: now, text: text.to_string(), pinned: true });
            }
        }
        rest = &rest[end + 1..];
    }
    entries
}

pub fn image_fits_limits(source_bytes: usize, current_items: usize) -> bool {
    source_bytes > 0 && source_bytes <= MAX_IMAGE_BYTES && current_items < MAX_IMAGE_ITEMS
}

pub fn preview_payload_bytes(items: usize) -> usize {
    items.min(MAX_IMAGE_ITEMS) * PREVIEW_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_text_survives_expiry_and_unpinned_text_does_not() {
        let mut h = vec![
            Entry { at: 1, text: "kept".into(), pinned: true },
            Entry { at: 1, text: "expired".into(), pinned: false },
        ];
        prune(&mut h, KEEP_SECS + 2);
        assert_eq!(h.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["kept"]);
    }

    #[test]
    fn search_is_case_insensitive_unicode_and_pins_sort_first() {
        let h = vec![
            Entry { at: 30, text: "café déjà".into(), pinned: false },
            Entry { at: 10, text: "CAFÉ".into(), pinned: true },
            Entry { at: 40, text: "unrelated".into(), pinned: false },
        ];
        assert_eq!(filtered_indices(&h, "CAFÉ"), [1, 0]);
        assert_eq!(filtered_indices(&h, "déjà"), [0]);
    }

    #[test]
    fn pin_serialization_round_trips_newlines_and_only_pins() {
        let h = vec![
            Entry { at: 1, text: "first\nsecond".into(), pinned: true },
            Entry { at: 2, text: "private unpinned".into(), pinned: false },
        ];
        let decoded = decode_pins(&encode_pins(&h), 99);
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].text, "first\nsecond");
        assert!(decoded[0].pinned);
        assert_eq!(decoded[0].at, 99);
    }

    #[test]
    fn image_limits_bound_source_count_and_preview_memory() {
        assert!(image_fits_limits(MAX_IMAGE_BYTES, 9));
        assert!(!image_fits_limits(MAX_IMAGE_BYTES + 1, 0));
        assert!(!image_fits_limits(10, MAX_IMAGE_ITEMS));
        assert_eq!(preview_payload_bytes(10), 655_360);
        assert_eq!(preview_payload_bytes(11), 655_360);
    }
}
