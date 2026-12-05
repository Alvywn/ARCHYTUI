#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub at_ms: i64,
    pub text: String,
    pub words: Vec<Word>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub at_ms: i64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnhancedError {
    TooLarge,
    MissingLineTimestamp,
    MalformedTag,
    BackwardsTime,
}

pub const MAX_LRC_BYTES: u64 = 1024 * 1024;
pub const MAX_LRC_LINE_BYTES: usize = 4 * 1024;
pub const MAX_LRC_LINES: usize = 10_000;
pub const MAX_LRC_WORDS: usize = 50_000;

pub fn valid_lrc_size(bytes: u64) -> bool {
    bytes <= MAX_LRC_BYTES
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    pub synced: bool,
}

fn stamp(tag: &str) -> Option<i64> {
    if tag.is_empty() || !tag.bytes().all(|b| b.is_ascii_digit() || b == b':' || b == b'.') {
        return None;
    }
    let parts: Vec<&str> = tag.split(':').collect();
    let (min, sec, frac) = match parts.as_slice() {
        [m, s] => match s.split_once('.') {
            Some((s, f)) => (*m, s, f),
            None => (*m, *s, ""),
        },
        [m, s, f] => (*m, *s, *f),
        _ => return None,
    };
    let min: i64 = min.parse().ok()?;
    let sec: i64 = sec.parse().ok()?;
    if sec >= 60 || frac.len() > 3 {
        return None;
    }
    let ms = if frac.is_empty() { 0 } else { frac.parse::<i64>().ok()? * 10i64.pow(3 - frac.len() as u32) };
    min.checked_mul(60_000)?.checked_add(sec.checked_mul(1000)?)?.checked_add(ms)
}

fn enhanced_word_stamp(tag: &str) -> Option<i64> {
    let (minutes, seconds) = tag.split_once(':')?;
    if minutes.is_empty() || !minutes.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let (whole, fraction) = match seconds.split_once('.') {
        Some((whole, fraction)) if !fraction.is_empty() && fraction.len() <= 3
            && fraction.bytes().all(|b| b.is_ascii_digit()) => (whole, Some(fraction)),
        Some(_) => return None,
        None => (seconds, None),
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) { return None; }
    stamp(&match fraction { Some(fraction) => format!("{minutes}:{whole}.{fraction}"), None => format!("{minutes}:{whole}") })
}

fn strip_word_stamps(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut cursor = 0;
    while let Some(rel) = s[cursor..].find('<') {
        let open = cursor + rel;
        out.push_str(&s[cursor..open]);
        let Some(close_rel) = s[open + 1..].find('>') else {
            out.push_str(&s[open..]);
            cursor = s.len();
            break;
        };
        let close = open + 1 + close_rel;
        if stamp(&s[open + 1..close]).is_some() { cursor = close + 1; }
        else { out.push_str(&s[open..=close]); cursor = close + 1; }
    }
    if cursor < s.len() { out.push_str(&s[cursor..]); }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse(src: &str) -> Lyrics {
    if !valid_lrc_size(src.len() as u64) { return Lyrics::default(); }
    let mut offset = 0i64;
    let mut timed: Vec<Line> = Vec::new();
    let mut plain: Vec<String> = Vec::new();
    for raw in src.trim_start_matches('\u{feff}').lines().take(MAX_LRC_LINES) {
        let mut end = raw.len().min(MAX_LRC_LINE_BYTES);
        while !raw.is_char_boundary(end) { end -= 1; }
        let raw = &raw[..end];
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        let mut meta = false;
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[1..end];
            if let Some(ms) = stamp(tag) {
                stamps.push(ms);
            } else if stamps.is_empty() {
                if let Some(v) = tag.strip_prefix("offset:") {
                    offset = v.trim().trim_start_matches('+').parse().unwrap_or(0);
                }
                meta = tag.contains(':');
            }
            rest = rest[end + 1..].trim_start();
            if meta {
                break;
            }
        }
        if meta && stamps.is_empty() {
            continue;
        }
        let text = strip_word_stamps(rest);
        if stamps.is_empty() {
            plain.push(text);
        } else {
            for ms in stamps {
                timed.push(Line { at_ms: ms, text: text.clone(), words: Vec::new() });
                if timed.len() > MAX_LRC_LINES { return Lyrics::default(); }
            }
        }
    }
    if !timed.is_empty() {
        for l in &mut timed {
            l.at_ms = (l.at_ms - offset).max(0);
        }
        timed.sort_by_key(|l| l.at_ms);
        return Lyrics { lines: timed, synced: true };
    }
    let mut lines: Vec<Line> = Vec::new();
    for t in plain {
        if lines.len() >= MAX_LRC_LINES { return Lyrics::default(); }
        if t.is_empty() && lines.last().is_none_or(|l| l.text.is_empty()) {
            continue;
        }
        lines.push(Line { at_ms: 0, text: t, words: Vec::new() });
    }
    while lines.last().is_some_and(|l| l.text.is_empty()) {
        lines.pop();
    }
    Lyrics { lines, synced: false }
}

fn push_words(text: &str, at_ms: i64, words: &mut Vec<Word>) -> bool {
    for text in text.split_whitespace() {
        if words.len() >= MAX_LRC_WORDS { return false; }
        words.push(Word { at_ms, text: text.to_string() });
    }
    true
}

/// Strictly parse enhanced LRC timestamps. Plain timestamped lines remain valid and have no word timings.
pub fn parse_enhanced(src: &str) -> Result<Lyrics, EnhancedError> {
    if !valid_lrc_size(src.len() as u64) { return Err(EnhancedError::TooLarge); }
    let mut offset = 0i64;
    let mut lines = Vec::new();
    let mut previous = None;
    let mut total_words = 0usize;
    for raw in src.trim_start_matches('\u{feff}').lines() {
        let mut rest = raw.trim();
        if rest.is_empty() { continue; }
        let mut line_time = None;
        let mut metadata = false;
        while rest.starts_with('[') {
            let end = rest.find(']').ok_or(EnhancedError::MalformedTag)?;
            let tag = &rest[1..end];
            if let Some(time) = stamp(tag) {
                if line_time.is_some() { return Err(EnhancedError::MalformedTag); }
                if previous.is_some_and(|last| time < last) { return Err(EnhancedError::BackwardsTime); }
                previous = Some(time);
                line_time = Some(time);
            } else if let Some(value) = tag.strip_prefix("offset:") {
                offset = value.trim().parse().map_err(|_| EnhancedError::MalformedTag)?;
                metadata = true;
            } else if line_time.is_none() && tag.contains(':') {
                metadata = true;
            } else {
                return Err(EnhancedError::MalformedTag);
            }
            rest = rest[end + 1..].trim_start();
            if metadata { break; }
        }
        let Some(line_time) = line_time else {
            if metadata { continue; }
            return Err(EnhancedError::MissingLineTimestamp);
        };

        let mut words = Vec::new();
        let mut plain = String::new();
        let mut word_time = line_time;
        let mut saw_word_tag = false;
        while let Some(start) = rest.find('<') {
            let Some(close) = rest[start + 1..].find('>') else { return Err(EnhancedError::MalformedTag) };
            let end = start + 1 + close;
            let time = enhanced_word_stamp(&rest[start + 1..end]).ok_or(EnhancedError::MalformedTag)?;
            if time < previous.unwrap_or(line_time) || time < word_time || time < line_time {
                return Err(EnhancedError::BackwardsTime);
            }
            let prefix = &rest[..start];
            if !prefix.is_empty() && !prefix.chars().last().is_some_and(char::is_whitespace) {
                return Err(EnhancedError::MalformedTag);
            }
            if !push_words(prefix, word_time, &mut words) { return Err(EnhancedError::TooLarge); }
            plain.push_str(prefix);
            previous = Some(time);
            word_time = time;
            saw_word_tag = true;
            rest = &rest[end + 1..];
        }
        if !push_words(rest, word_time, &mut words) { return Err(EnhancedError::TooLarge); }
        plain.push_str(rest);
        let text = plain.split_whitespace().collect::<Vec<_>>().join(" ");
        if !saw_word_tag { words.clear(); }
        if lines.len() >= MAX_LRC_LINES { return Err(EnhancedError::TooLarge); }
        total_words += words.len();
        if total_words > MAX_LRC_WORDS { return Err(EnhancedError::TooLarge); }
        let words = words.into_iter().map(|mut word| {
            word.at_ms = word.at_ms.saturating_sub(offset).max(0);
            word
        }).collect();
        lines.push(Line { at_ms: line_time.saturating_sub(offset).max(0), text, words });
    }
    let synced = !lines.is_empty();
    Ok(Lyrics { lines, synced })
}

impl Lyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.iter().all(|l| l.text.is_empty())
    }

    pub fn index_at(&self, t_ms: i64) -> Option<usize> {
        if !self.synced {
            return None;
        }
        let p = self.lines.partition_point(|l| l.at_ms <= t_ms);
        p.checked_sub(1)
    }

    pub fn current(&self, t_ms: i64) -> Option<&str> {
        let i = self.index_at(t_ms)?;
        let t = self.lines[i].text.as_str();
        (!t.is_empty()).then_some(t)
    }

    pub fn next_change_ms(&self, t_ms: i64) -> Option<i64> {
        if !self.synced {
            return None;
        }
        let p = self.lines.partition_point(|l| l.at_ms <= t_ms);
        self.lines.get(p).map(|l| l.at_ms)
    }

    pub fn progress(&self, t_ms: i64) -> f32 {
        let Some(i) = self.index_at(t_ms) else { return 0.0 };
        let start = self.lines[i].at_ms;
        let end = self.lines.get(i + 1).map_or(start + 4000, |l| l.at_ms).max(start + 1);
        ((t_ms - start) as f32 / (end - start) as f32).clamp(0.0, 1.0)
    }

    pub fn window(&self, t_ms: i64, before: usize, after: usize) -> Vec<(usize, bool)> {
        let n = self.lines.len();
        if n == 0 {
            return Vec::new();
        }
        let (center, active) = match self.index_at(t_ms) {
            Some(i) => (i, true),
            None => (0, false),
        };
        let from = center.saturating_sub(before);
        let to = (center + after + 1).min(n);
        (from..to).map(|i| (i, active && i == center)).collect()
    }

    pub fn words_for_line(&self, index: usize, estimate: bool) -> Vec<Word> {
        let Some(line) = self.lines.get(index) else { return Vec::new() };
        if !line.words.is_empty() { return line.words.clone(); }
        if !estimate { return Vec::new(); }
        let words: Vec<&str> = line.text.split_whitespace().take(MAX_LRC_WORDS + 1).collect();
        if words.len() > MAX_LRC_WORDS { return Vec::new(); }
        let total: usize = words.iter().map(|word| word.chars().count().max(1)).sum();
        if total == 0 { return Vec::new(); }
        let end = self.lines.get(index + 1).map_or(line.at_ms.saturating_add(4000), |next| next.at_ms)
            .max(line.at_ms.saturating_add(1));
        let duration = end.saturating_sub(line.at_ms).max(1);
        let mut consumed = 0usize;
        words.into_iter().map(|text| {
            let offset = (duration as i128 * consumed as i128 / total as i128).min(i64::MAX as i128) as i64;
            let at_ms = line.at_ms.saturating_add(offset);
            consumed += text.chars().count().max(1);
            Word { at_ms, text: text.to_string() }
        }).collect()
    }

    pub fn word_index(&self, line: usize, t_ms: i64, estimate: bool) -> Option<usize> {
        let words = self.words_for_line(line, estimate);
        words.partition_point(|word| word.at_ms <= t_ms).checked_sub(1)
    }

    pub fn next_word_change_ms(&self, t_ms: i64, estimate: bool) -> Option<i64> {
        let mut next = None;
        for (index, line) in self.lines.iter().enumerate() {
            if !line.words.is_empty() {
                for word in &line.words {
                    if word.at_ms > t_ms && next.is_none_or(|at_ms| word.at_ms < at_ms) { next = Some(word.at_ms); }
                }
            } else if estimate {
                for word in self.words_for_line(index, true) {
                    if word.at_ms > t_ms && next.is_none_or(|at_ms| word.at_ms < at_ms) { next = Some(word.at_ms); }
                }
            }
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SONG: &str = "\u{feff}[ar:Penyanyi]\n[ti:Judul]\n[offset:+200]\n\n[00:05.00]Baris satu\n[00:09.5]Baris <00:10.00>dua  di sini\n[00:14.120][00:30.00]Reff\n[00:20.00]\n[00:25:50]Baris empat\n";

    #[test]
    fn stamps_in_every_common_form() {
        assert_eq!(stamp("01:02"), Some(62_000));
        assert_eq!(stamp("01:02.5"), Some(62_500));
        assert_eq!(stamp("01:02.05"), Some(62_050));
        assert_eq!(stamp("01:02.123"), Some(62_123));
        assert_eq!(stamp("01:02:30"), Some(62_300));
        assert_eq!(stamp("ar:x"), None);
        assert_eq!(stamp("01:75.00"), None);
        assert_eq!(stamp(""), None);
    }

    #[test]
    fn parses_synced_lyrics_with_offset_repeats_gaps_and_word_stamps() {
        let l = parse(SONG);
        assert!(l.synced);
        let got: Vec<(i64, &str)> = l.lines.iter().map(|x| (x.at_ms, x.text.as_str())).collect();
        assert_eq!(
            got,
            vec![(4800, "Baris satu"), (9300, "Baris dua di sini"), (13_920, "Reff"), (19_800, ""), (25_300, "Baris empat"), (29_800, "Reff")]
        );
    }

    #[test]
    fn current_line_follows_the_song_position() {
        let l = parse(SONG);
        assert_eq!(l.current(0), None, "sebelum baris pertama");
        assert_eq!(l.current(4800), Some("Baris satu"));
        assert_eq!(l.current(9299), Some("Baris satu"));
        assert_eq!(l.current(9300), Some("Baris dua di sini"));
        assert_eq!(l.current(21_000), None, "jeda instrumental tampil kosong");
        assert_eq!(l.current(99_000), Some("Reff"));
        assert_eq!(l.next_change_ms(10_000), Some(13_920));
        assert_eq!(l.next_change_ms(40_000), None);
        assert!((l.progress(4800 + 2250) - 0.5).abs() < 1e-3);
    }

    #[test]
    fn window_centres_on_the_active_line() {
        let l = parse(SONG);
        assert_eq!(l.window(10_000, 1, 1), vec![(0, false), (1, true), (2, false)]);
        assert_eq!(l.window(0, 1, 1), vec![(0, false), (1, false)]);
        assert_eq!(l.window(99_000, 1, 1), vec![(4, false), (5, true)]);
    }

    #[test]
    fn plain_lyrics_are_not_synced() {
        let l = parse("\n\nVerse one\nline two\n\n\n\nChorus\n\n");
        assert!(!l.synced);
        let t: Vec<&str> = l.lines.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(t, vec!["Verse one", "line two", "", "Chorus"]);
        assert_eq!(l.current(5000), None);
        assert_eq!(l.next_change_ms(0), None);
        assert!(parse("[ar:x]\n[ti:y]\n").is_empty());
    }

    #[test]
    fn enhanced_lrc_parses_word_times_and_keeps_line_text() {
        let l = parse_enhanced("[offset:+100]\n\n[00:01.00]<00:01.10>Hello <00:01.50>world\n").unwrap();
        assert!(l.synced);
        assert_eq!(l.lines[0].at_ms, 900);
        assert_eq!(l.lines[0].text, "Hello world");
        assert_eq!(l.lines[0].words, vec![
            Word { at_ms: 1000, text: "Hello".into() },
            Word { at_ms: 1400, text: "world".into() },
        ]);
        assert_eq!(l.word_index(0, 1400, false), Some(1));
    }

    #[test]
    fn enhanced_lrc_rejects_malformed_or_backwards_tags() {
        assert_eq!(parse_enhanced("[00:01.00]word <bad>"), Err(EnhancedError::MalformedTag));
        assert_eq!(parse_enhanced("[00:01.00]word <00:01.20"), Err(EnhancedError::MalformedTag));
        assert_eq!(parse_enhanced("[00:01.00]word <00:01.>"), Err(EnhancedError::MalformedTag));
        assert_eq!(parse_enhanced("[00:01.00]word <00:01:20>"), Err(EnhancedError::MalformedTag));
        assert_eq!(parse_enhanced("[00:01.00]<00:01.10>hel<00:01.50>lo"), Err(EnhancedError::MalformedTag));
        assert_eq!(parse_enhanced("[00:02.00]<00:02.50>later\n[00:03.00]<00:02.40>earlier"), Err(EnhancedError::BackwardsTime));
        assert_eq!(parse_enhanced("[00:02.00]<00:02.50>later\n[00:01.00]earlier"), Err(EnhancedError::BackwardsTime));
    }

    #[test]
    fn enhanced_lrc_ignores_blank_lines_and_accepts_line_only_timing() {
        let l = parse_enhanced("\n[ar:Artist]\n\n[00:01.00]first line\n\n[00:04.00]next\n").unwrap();
        assert_eq!(l.lines.len(), 2);
        assert!(l.lines.iter().all(|line| line.words.is_empty()));
        assert_eq!(l.words_for_line(0, false), Vec::new());
    }

    #[test]
    fn estimated_word_timing_uses_character_weight_and_line_duration() {
        let l = parse("[00:00.00]a longer\n[00:03.00]end");
        let words = l.words_for_line(0, true);
        assert_eq!(words.iter().map(|word| word.at_ms).collect::<Vec<_>>(), vec![0, 428]);
        assert_eq!(l.word_index(0, 427, true), Some(0));
        assert_eq!(l.word_index(0, 428, true), Some(1));
    }

    #[test]
    fn lrc_size_limit_is_bounded() {
        assert!(valid_lrc_size(MAX_LRC_BYTES));
        assert!(!valid_lrc_size(MAX_LRC_BYTES + 1));
        assert_eq!(parse_enhanced(&"x".repeat(MAX_LRC_BYTES as usize + 1)), Err(EnhancedError::TooLarge));
        assert_eq!(stamp("9223372036854775807:00"), None);
    }

    #[test]
    fn plain_lrc_handles_malformed_stamp_patterns_and_bounds_lines() {
        for input in ["<".repeat(1024 * 1024 - 10), "<>".repeat(512 * 1024 - 5)] {
            let parsed = parse(&format!("[00:01.00]{input}"));
            assert_eq!(parsed.lines.len(), 1);
            assert!(parsed.lines[0].text.len() <= MAX_LRC_LINE_BYTES);
        }
        assert_eq!(strip_word_stamps("<bad<00:01.00>teks>"), "<bad<00:01.00>teks>");
        assert_eq!(strip_word_stamps("teks <rusak"), "teks <rusak");
        assert_eq!(strip_word_stamps(""), "");
        assert_eq!(strip_word_stamps("é<00:01.00>界"), "é界");
    }

    #[test]
    fn enhanced_parser_bounds_word_and_line_counts() {
        let many_words = format!("[00:00.00]<00:00.01>{}", "a ".repeat(MAX_LRC_WORDS + 1));
        assert_eq!(parse_enhanced(&many_words), Err(EnhancedError::TooLarge));
        let many_lines = (0..=MAX_LRC_LINES).map(|i| format!("[{:02}:{:02}.00]x", i / 60, i % 60)).collect::<Vec<_>>().join("\n");
        assert_eq!(parse_enhanced(&many_lines), Err(EnhancedError::TooLarge));
        let large_line = parse(&format!("[00:00.00]{}", "a ".repeat(MAX_LRC_WORDS + 1)));
        assert!(large_line.lines[0].text.len() <= MAX_LRC_LINE_BYTES);
    }
}


