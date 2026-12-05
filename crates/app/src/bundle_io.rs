use nacre_core::bundle::{BundleError, MAX_BUNDLE_BYTES};
use std::io::{self, Read};
use std::path::Path;

pub fn read_limited<R: Read>(reader: R) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(MAX_BUNDLE_BYTES.min(64 * 1024));
    reader.take((MAX_BUNDLE_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BUNDLE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, BundleError::TooLarge));
    }
    Ok(bytes)
}

pub fn read_file(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    read_limited(std::fs::File::open(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn enforces_size_boundary_and_empty_input() {
        assert_eq!(read_limited(Cursor::new(vec![0; MAX_BUNDLE_BYTES])).unwrap().len(), MAX_BUNDLE_BYTES);
        assert_eq!(read_limited(Cursor::new(Vec::<u8>::new())).unwrap(), Vec::<u8>::new());
        assert_eq!(read_limited(Cursor::new(vec![0; MAX_BUNDLE_BYTES + 1])).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}
