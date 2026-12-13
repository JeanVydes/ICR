//! Committing a generated snapshot as a new immutable generation.
//!
//! The steps, in order, under the publisher lock:
//!
//! 1. **Stage**: write every artifact into `staging/<generation>`, re-read it
//!    and check its digest, then synchronize it when the declared durability
//!    requires it.
//! 2. **Commit**: rename the staging directory to `generations/<generation>`.
//!    It is now immutable and complete.
//! 3. **Publish**: write a relative reference entry next to the output and
//!    rename it over the output. This is the only step readers can observe, and
//!    it is one atomic replacement: the previous generation stays intact.
//! 4. **Retain**: keep the newest [`super::RETAINED_GENERATIONS`] generations.
//!
//! Every failure up to step 3 leaves the reference pointing at the previous
//! generation; the new generation, if committed, is simply reclaimed later.
//! Cleanup never runs before the reference is replaced, so no failure can
//! destroy the only valid generation. A failure after the reference was
//! replaced is reported as [`PublicationOutcome::PublishedWithCleanupFailure`],
//! which is a successful publication with an incomplete cleanup, not a failure.

use std::path::{Path, PathBuf};

use norte_core::Digest;

use crate::ledger::SnapshotArtifact;

use super::{
    Durability, GenerationId, PublicationError, PublicationOutcome, Snapshot,
    durability::{sync_directory, sync_file},
    layout::{Layout, reference_name},
    lock::PublishLock,
    retain,
};

/// Publishes `snapshot` below `output` with process-crash durability.
///
/// The previous published generation remains readable throughout, and remains
/// the only reachable one unless the new generation was fully written,
/// verified and committed.
///
/// # Errors
///
/// Returns [`PublicationError`] when staging, verifying or replacing the
/// reference fails. A failure after the reference was replaced is not an
/// error: it is reported as
/// [`PublicationOutcome::PublishedWithCleanupFailure`].
pub fn publish(snapshot: &Snapshot, output: &Path) -> Result<PublicationOutcome, PublicationError> {
    publish_with(snapshot, output, Durability::ProcessCrash)
}

/// Publishes `snapshot` below `output`, declaring what it survives.
///
/// With [`Durability::MachineCrash`] every written file and every directory on
/// the path to the new reference is synchronized before the reference is
/// replaced, so a completed publication survives a power loss. With
/// [`Durability::ProcessCrash`] the publication survives a killed process but
/// not a lost page cache. See [`Durability`] for the exact distinction and the
/// platform limitations.
///
/// # Errors
///
/// Returns [`PublicationError`] when staging, verifying, synchronizing or
/// replacing the reference fails.
pub fn publish_with(
    snapshot: &Snapshot,
    output: &Path,
    durability: Durability,
) -> Result<PublicationOutcome, PublicationError> {
    let layout = Layout::new(output)?;
    layout.ensure()?;
    let _lock = PublishLock::acquire(layout.root())?;
    retain::reclaim_staging(&layout)?;
    let id = GenerationId::fresh();
    let staging = layout.staging_of(&id);
    stage(snapshot, &staging, durability)?;
    let generation = layout.generation(&id);
    std::fs::rename(&staging, &generation).map_err(|source| PublicationError::Io {
        path: staging.clone(),
        source,
    })?;
    if durability.requires_sync() {
        sync_directory(&layout.generations()).map_err(|source| PublicationError::Io {
            path: layout.generations(),
            source,
        })?;
    }
    // After the reference is replaced the new generation is visible, whatever
    // happens to durability or retention: those outcomes say so instead of
    // pretending nothing was published.
    let aftermath = replace_reference(&layout, &id, durability)?;
    Ok(match aftermath {
        PublicationAftermath::Undurable { path, source } => {
            PublicationOutcome::PublishedUndurable {
                generation: id.clone(),
                error: PublicationError::Io { path, source },
            }
        }
        PublicationAftermath::Complete => retain::retain(&layout, &id, durability),
    })
}

/// Writes and verifies every artifact of `snapshot` into `staging`.
fn stage(
    snapshot: &Snapshot,
    staging: &Path,
    durability: Durability,
) -> Result<(), PublicationError> {
    std::fs::create_dir_all(staging).map_err(|source| PublicationError::Io {
        path: staging.to_owned(),
        source,
    })?;
    for artifact in &snapshot.artifacts {
        write_artifact(artifact, staging, durability)?;
    }
    if durability.requires_sync() {
        sync_directories_of(snapshot, staging)?;
    }
    Ok(())
}

/// Writes one artifact, then verifies the bytes that reached the disk.
fn write_artifact(
    artifact: &SnapshotArtifact,
    staging: &Path,
    durability: Durability,
) -> Result<(), PublicationError> {
    let path = staging.join(artifact.path());
    if let Some(directory) = path.parent() {
        std::fs::create_dir_all(directory).map_err(|source| PublicationError::Io {
            path: directory.to_owned(),
            source,
        })?;
    }
    std::fs::write(&path, artifact.bytes()).map_err(|source| PublicationError::Io {
        path: path.clone(),
        source,
    })?;
    if durability.requires_sync() {
        sync_file(&path).map_err(|source| PublicationError::Io {
            path: path.clone(),
            source,
        })?;
    }
    let written = std::fs::read(&path).map_err(|source| PublicationError::Io {
        path: path.clone(),
        source,
    })?;
    if Digest::of(&written) != Digest::of(artifact.bytes()) {
        return Err(PublicationError::Corrupted {
            path: artifact.path().to_owned(),
        });
    }
    Ok(())
}

/// Synchronizes every directory created for `snapshot`'s artifacts.
fn sync_directories_of(snapshot: &Snapshot, staging: &Path) -> Result<(), PublicationError> {
    let mut directories: Vec<PathBuf> = snapshot
        .artifacts
        .iter()
        .filter_map(|artifact| staging.join(artifact.path()).parent().map(Path::to_owned))
        .collect();
    directories.push(staging.to_owned());
    directories.sort();
    directories.dedup();
    for directory in directories {
        sync_directory(&directory).map_err(|source| PublicationError::Io {
            path: directory,
            source,
        })?;
    }
    Ok(())
}

/// What happened once the reference was replaced.
///
/// Replacing the reference is the moment the publication becomes visible, so
/// failures after it are reported as an outcome, not as a failed publication.
pub(super) enum PublicationAftermath {
    /// The reference was replaced and made durable.
    Complete,
    /// The reference was replaced, but its durability was not established.
    Undurable {
        /// The directory whose synchronization failed.
        path: PathBuf,
        /// Why it failed.
        source: std::io::Error,
    },
}

/// Atomically points the reference at generation `id`.
fn replace_reference(
    layout: &Layout,
    id: &GenerationId,
    durability: Durability,
) -> Result<PublicationAftermath, PublicationError> {
    let reference = layout.reference();
    if reference
        .symlink_metadata()
        .is_ok_and(|metadata| !metadata.file_type().is_symlink())
    {
        // A pre-generation distribution lives at the reference itself. It is
        // left untouched: the reference cannot be replaced atomically over it.
        return Err(PublicationError::NotADirectory {
            path: reference.to_owned(),
        });
    }
    let entry = layout.parent().join(reference_name(reference, id));
    let target = layout.relative_target(id);
    remove_entry(&entry)?;
    create_reference(&entry, &target)?;
    if durability.requires_sync() {
        sync_directory(layout.parent()).map_err(|source| PublicationError::Io {
            path: layout.parent().to_owned(),
            source,
        })?;
    }
    std::fs::rename(&entry, reference).map_err(|source| PublicationError::Io {
        path: reference.to_owned(),
        source,
    })?;
    // The reference was replaced: from here on the new generation is visible
    // to every reader, so a failure is a durability or cleanup failure, never
    // an unpublication. `replace_reference` reports it as such.
    if durability.requires_sync() {
        if let Err(source) = sync_directory(layout.parent()) {
            return Ok(PublicationAftermath::Undurable {
                path: layout.parent().to_owned(),
                source,
            });
        }
    }
    Ok(PublicationAftermath::Complete)
}

/// Creates the reference entry `entry` pointing at `target`.
fn create_reference(entry: &Path, target: &Path) -> Result<(), PublicationError> {
    #[cfg(unix)]
    let created = std::os::unix::fs::symlink(target, entry);
    #[cfg(not(unix))]
    let created = std::os::windows::fs::symlink_dir(target, entry);
    created.map_err(|source| PublicationError::Io {
        path: entry.to_owned(),
        source,
    })
}

/// Removes an entry of any kind, if it exists.
pub(super) fn remove_entry(path: &Path) -> Result<(), PublicationError> {
    let Ok(metadata) = path.symlink_metadata() else {
        return Ok(());
    };
    let removed = if metadata.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    removed.map_err(|source| PublicationError::Io {
        path: path.to_owned(),
        source,
    })
}
