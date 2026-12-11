//! What a successful publication promises after a crash.
//!
//! Two failures are distinguished, because they need different guarantees:
//!
//! - A **process crash** (the publisher is killed, its machine keeps running)
//!   loses only what the process held in memory. Every byte it already wrote
//!   stays in the operating system's page cache and survives, so a rename that
//!   returned is visible to every later reader.
//! - A **machine crash** (power loss, kernel panic) loses everything the
//!   operating system had not flushed to the storage device. Surviving it
//!   requires the files and directories on the path to the new data to be
//!   synchronized before the publication is reported successful.
//!
//! [`Durability::ProcessCrash`] is the default: it is cheap and needs no
//! privilege. [`Durability::MachineCrash`] additionally synchronizes every
//! written file, every created directory, the generation directory and its
//! parents, and the directory holding the publication reference, in that order:
//! data first, then the references that make it reachable.
//!
//! Even [`Durability::MachineCrash`] is not transactional durability. It makes
//! the *completed* publication durable; a crash in the middle can still leave
//! staging or retention debris, which the next publication reclaims under its
//! lock. It never leaves a reader with a partial generation: the reference is
//! replaced by one atomic rename of a prepared entry.
//!
//! Directory synchronization is not portable. On Windows a directory cannot be
//! opened as a file for flushing, so [`sync_directory`] is a documented no-op
//! there: the metadata operations of NTFS are journaled by the filesystem
//! itself, but this crate does not claim a machine-crash guarantee on Windows.
//! On Unix, every directory on the path is synchronized.

use std::path::Path;

/// What a successful publication survives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Durability {
    /// The publication survives a process crash: the OS keeps the writes.
    #[default]
    ProcessCrash,
    /// The publication survives a machine crash: files and directories on the
    /// path to it are synchronized before it is reported successful.
    MachineCrash,
}

impl Durability {
    /// Whether the declaration requires explicit synchronization.
    #[must_use]
    pub const fn requires_sync(self) -> bool {
        matches!(self, Self::MachineCrash)
    }
}

/// Flushes a directory's entries to stable storage when the platform allows it.
///
/// A directory's *contents* are durable only after the directory itself is
/// synchronized: a rename can otherwise be lost while the renamed file's data
/// survives. This is a no-op on Windows, where a directory cannot be opened for
/// flushing; that limitation is documented in the module documentation rather
/// than assumed away.
///
/// # Errors
///
/// Returns the underlying I/O error when the directory cannot be opened or
/// synchronized.
pub fn sync_directory(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::File::open(path)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

/// Flushes a written file's data and metadata to stable storage.
///
/// # Errors
///
/// Returns the underlying I/O error when the file cannot be opened or
/// synchronized.
pub fn sync_file(path: &Path) -> std::io::Result<()> {
    // Opened for writing so that flushing works on every platform, including
    // Windows, where a read-only handle cannot be flushed. Opening does not
    // truncate.
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)?
        .sync_all()
}
