pub const MAX_FILES: usize = 5_000;
pub const MAX_TOTAL_BYTES: u64 = 4 * 1024 * 1024 * 1024;
pub const MAX_DEPTH: usize = 64;
pub const MAX_NAME_BYTES: usize = 4_096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub size: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidRoot,
    UnsafePath,
    NameTooLong,
    TooManyFiles,
    TooDeep,
    TooLarge,
    DuplicatePath,
    Zip32Limit,
}

pub fn normalize_relative_path(path: &str) -> Result<String, Error> {
    if path.starts_with(['/', '\\']) {
        return Err(Error::UnsafePath);
    }
    let normalized = path.replace('\\', "/");
    let mut parts = Vec::new();
    for (i, part) in normalized.split('/').enumerate() {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || (i == 0 && part.as_bytes().get(1) == Some(&b':')) || part.contains(':') {
            return Err(Error::UnsafePath);
        }
        parts.push(part);
    }
    if parts.is_empty() {
        return Err(Error::InvalidRoot);
    }
    if parts.len() > MAX_DEPTH {
        return Err(Error::TooDeep);
    }
    if parts.iter().any(|p| p.len() > MAX_NAME_BYTES) {
        return Err(Error::NameTooLong);
    }
    let out = parts.join("/");
    if out.len() > MAX_NAME_BYTES {
        return Err(Error::NameTooLong);
    }
    Ok(out)
}

pub fn build_entries(root_name: &str, files: &[(String, u64)]) -> Result<Vec<Entry>, Error> {
    let root = normalize_relative_path(root_name)?;
    if root.contains('/') {
        return Err(Error::InvalidRoot);
    }
    if files.len() > MAX_FILES {
        return Err(Error::TooManyFiles);
    }
    let mut total = 0u64;
    let mut entries = Vec::with_capacity(files.len());
    for (relative, size) in files {
        total = total.checked_add(*size).ok_or(Error::TooLarge)?;
        if total > MAX_TOTAL_BYTES {
            return Err(Error::TooLarge);
        }
        let rel = normalize_relative_path(relative)?;
        let name = format!("{root}/{rel}");
        let depth = name.split('/').count();
        if depth > MAX_DEPTH {
            return Err(Error::TooDeep);
        }
        if name.len() > MAX_NAME_BYTES {
            return Err(Error::NameTooLong);
        }
        if entries.iter().any(|e: &Entry| e.name == name) {
            return Err(Error::DuplicatePath);
        }
        entries.push(Entry { name, size: *size });
    }
    let estimated = estimated_size(&entries)?;
    // Leave room for a bounded warning entry if a source disappears while streaming.
    if estimated > u32::MAX as u64 - 1024 * 1024 {
        return Err(Error::Zip32Limit);
    }
    Ok(entries)
}

pub fn estimated_size(entries: &[Entry]) -> Result<u64, Error> {
    let mut size = 22u64;
    for e in entries {
        let n = u64::try_from(e.name.len()).map_err(|_| Error::NameTooLong)?;
        size = size
            .checked_add(30 + 16 + 46 + n)
            .and_then(|s| s.checked_add(e.size))
            .ok_or(Error::Zip32Limit)?;
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_repeated_separators_and_dot_components() {
        assert_eq!(
            normalize_relative_path("a//./b\\c.txt"),
            Ok("a/b/c.txt".into())
        );
    }

    #[test]
    fn rejects_zip_slip_and_rooted_paths() {
        for path in [
            "../escape",
            "a/../../escape",
            "C:\\secret",
            "/rooted",
            "\\\\server\\share",
            "a/../b",
        ] {
            assert_eq!(
                normalize_relative_path(path),
                Err(Error::UnsafePath),
                "{path}"
            );
        }
    }

    #[test]
    fn preserves_unicode_names() {
        let entries = build_entries("資料", &[("café/日記.txt".into(), 7)]).unwrap();
        assert_eq!(entries[0].name, "資料/café/日記.txt");
    }

    #[test]
    fn empty_folder_produces_empty_manifest() {
        assert!(build_entries("empty", &[]).unwrap().is_empty());
        assert_eq!(estimated_size(&[]), Ok(22));
    }

    #[test]
    fn rejects_file_count_size_depth_and_oversized_names() {
        let many = vec![("a".into(), 0); MAX_FILES + 1];
        assert_eq!(build_entries("root", &many), Err(Error::TooManyFiles));
        assert_eq!(
            build_entries("root", &[("a".into(), MAX_TOTAL_BYTES + 1)]),
            Err(Error::TooLarge)
        );
        let deep = vec!["x"; MAX_DEPTH].join("/");
        assert_eq!(build_entries("r", &[(deep, 1)]), Err(Error::TooDeep));
        let long = "x".repeat(MAX_NAME_BYTES + 1);
        assert_eq!(build_entries("r", &[(long, 1)]), Err(Error::NameTooLong));
    }
}
