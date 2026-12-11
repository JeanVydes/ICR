//! Exclusive coordination between publishers of one distribution.
//!
//! Without a lock, two publishers could each move the reference and each
//! reclaim the other's generation. One publisher at a time per output
//! directory is enforced with an advisory exclusive lock on a lock file, which
//! the operating system releases when the holder exits for any reason,
//! including a crash. Waiters block until the holder is done.

use std::{fs::File, path::Path};

use super::PublicationError;

/// The lock file's name inside the publication root.
pub(crate) const LOCK_FILE: &str = "publish.lock";

/// An exclusive lock on one publication root, released when dropped.
#[derive(Debug)]
pub(crate) struct PublishLock {
    /// Held open for the lifetime of the lock: closing it releases the lock.
    _file: File,
}

/// A shared lock on one publication root, held while a reader consumes a
/// generation.
///
/// Retention takes the exclusive lock before removing generations, so a
/// generation a reader has pinned is never removed under it.
#[derive(Debug)]
pub(crate) struct ReaderLock {
    /// Held open for the lifetime of the lock: closing it releases the lock.
    _file: File,
}

impl ReaderLock {
    /// Acquires the shared lock of the publication root `root`.
    ///
    /// # Errors
    ///
    /// Returns [`PublicationError::Lock`] when the lock file cannot be opened
    /// or the lock cannot be acquired.
    pub(crate) fn acquire(root: &Path) -> Result<Self, PublicationError> {
        let file = open_lock(root)?;
        let path = root.join(LOCK_FILE);
        lock_shared(&file).map_err(|source| PublicationError::Lock { path, source })?;
        Ok(Self { _file: file })
    }
}

impl PublishLock {
    /// Acquires the exclusive lock of the publication root `root`.
    ///
    /// # Errors
    ///
    /// Returns [`PublicationError::Lock`] when the lock file cannot be opened
    /// or the lock cannot be acquired.
    pub(crate) fn acquire(root: &Path) -> Result<Self, PublicationError> {
        let path = root.join(LOCK_FILE);
        let file = open_lock(root)?;
        lock_exclusive(&file).map_err(|source| PublicationError::Lock { path, source })?;
        Ok(Self { _file: file })
    }
}

/// Opens the lock file of `root`, creating it if needed.
fn open_lock(root: &Path) -> Result<File, PublicationError> {
    let path = root.join(LOCK_FILE);
    std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .map_err(|source| PublicationError::Lock { path, source })
}

/// Blocks until this process holds the exclusive lock on `file`.
fn lock_exclusive(file: &File) -> std::io::Result<()> {
    rustix::fs::flock(file, rustix::fs::FlockOperation::LockExclusive)?;
    Ok(())
}

/// Blocks until this process holds a shared lock on `file`.
fn lock_shared(file: &File) -> std::io::Result<()> {
    rustix::fs::flock(file, rustix::fs::FlockOperation::LockShared)?;
    Ok(())
}
