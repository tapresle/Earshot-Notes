use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

const SQLITE_HEADER: &[u8] = b"SQLite format 3\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseFile {
    Missing,
    Unencrypted,
    Encrypted,
}

impl DatabaseFile {
    pub fn read(path: &Path) -> io::Result<Self> {
        let file = match File::open(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::Missing),
            file => file?,
        };
        let mut start = Vec::new();
        file.take(SQLITE_HEADER.len() as u64)
            .read_to_end(&mut start)?;
        Ok(if start.is_empty() {
            Self::Missing
        } else if start == SQLITE_HEADER {
            Self::Unencrypted
        } else {
            Self::Encrypted
        })
    }
}

#[cfg(test)]
mod tests;
