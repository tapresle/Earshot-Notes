use std::io;
use std::path::{Path, PathBuf};

use super::keeper::{KeeperError, KeyKeeper, KeySlot, save_and_check};

pub const LOCKED_PREFIX: &str = "earshot-locked-";
pub const RECORDINGS_DIR: &str = "recordings";
pub(super) const MOVING: &str = ".moving";

const MOVED: [&str; 4] = [
    "earshot.db",
    "earshot.db-wal",
    "earshot.db-shm",
    RECORDINGS_DIR,
];

#[derive(Debug, thiserror::Error)]
pub enum SetAsideError {
    #[error(transparent)]
    Key(#[from] KeeperError),
    #[error("your old meetings couldn't be moved: {0}")]
    Io(#[from] io::Error),
}

pub fn set_aside(dir: &Path, keeper: &dyn KeyKeeper, date: &str) -> Result<String, SetAsideError> {
    let moving = begin(dir, keeper, date)?;
    let folder = finish(dir, keeper, &moving)?;
    Ok(file_name(&folder))
}

pub fn finish_moves(dir: &Path, keeper: &dyn KeyKeeper) -> Result<(), SetAsideError> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if is_unfinished_move(&path) {
            finish(dir, keeper, &path)?;
        }
    }
    Ok(())
}

fn begin(dir: &Path, keeper: &dyn KeyKeeper, date: &str) -> Result<PathBuf, SetAsideError> {
    let name = unused_name(dir, date)?;
    if let Some(key) = keeper.read(&KeySlot::Current)? {
        save_and_check(keeper, &KeySlot::Locked(name.clone()), &key)?;
    }
    let moving = dir.join(format!("{name}{MOVING}"));
    std::fs::create_dir(&moving)?;
    Ok(moving)
}

fn finish(dir: &Path, keeper: &dyn KeyKeeper, moving: &Path) -> Result<PathBuf, SetAsideError> {
    for name in MOVED {
        move_without_replacing(&dir.join(name), &moving.join(name))?;
    }
    keeper.delete(&KeySlot::Current)?;
    let folder = dir.join(file_name(moving).trim_end_matches(MOVING));
    std::fs::rename(moving, &folder)?;
    Ok(folder)
}

fn move_without_replacing(from: &Path, to: &Path) -> io::Result<()> {
    if !from.try_exists()? {
        return Ok(());
    }
    if to.try_exists()? {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    std::fs::rename(from, to)
}

fn is_unfinished_move(path: &Path) -> bool {
    let name = file_name(path);
    path.is_dir() && name.starts_with(LOCKED_PREFIX) && name.ends_with(MOVING)
}

fn unused_name(dir: &Path, date: &str) -> io::Result<String> {
    let first = format!("{LOCKED_PREFIX}{date}");
    let mut last_number = 0;
    for entry in std::fs::read_dir(dir)? {
        let name = file_name(&entry?.path());
        last_number = last_number.max(folder_number(&name, &first).unwrap_or(0));
    }
    Ok(match last_number {
        0 => first,
        number => format!("{first}-{}", number + 1),
    })
}

fn folder_number(name: &str, first: &str) -> Option<u32> {
    match name.trim_end_matches(MOVING).strip_prefix(first)? {
        "" => Some(1),
        rest => rest.strip_prefix('-')?.parse().ok(),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests;
