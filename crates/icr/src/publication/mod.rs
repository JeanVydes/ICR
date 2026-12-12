//! Deterministic publication of Registry snapshots.
//!
//! A snapshot is a projection of one authoritative Registry revision, never
//! another source of knowledge. Generation is deterministic (the same Registry
//! and generator produce identical bytes) and publication is by immutable
//! generation: each distribution is written into its own directory, verified
//! by its recorded digest, and made reachable by one atomic replacement of the
//! publication reference. A reader observes either the complete previous
//! generation or the complete new one, never a mixture, and no failure removes
//! the generation the reference names.
//!
//! What a successful publication survives is declared explicitly by
//! [`Durability`]: a process crash by default, a machine crash when its
//! synchronization is requested. An atomic rename is not transactional
//! durability, and the two are never claimed to be the same.

mod artifact;
mod durability;
mod error;
mod generate;
mod layout;
mod lock;
mod publish;
mod retain;
mod verify;

use crate::ledger::SnapshotArtifact;

pub use durability::{Durability, sync_directory, sync_file};
pub use error::PublicationError;
pub use generate::{GENERATOR_VERSION, generate, generate_with_artifacts};
pub use layout::GenerationId;
pub use publish::{publish, publish_with};
pub use retain::RETAINED_GENERATIONS;
pub use verify::{
    MAX_ARTIFACT_BYTES, MAX_ARTIFACTS, MAX_DISTRIBUTION_BYTES, MAX_MANIFEST_BYTES, verify,
};

use crate::ledger::SnapshotManifest;

/// A generated distribution, held in memory before it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// The manifest, excluding itself from the artifacts.
    pub manifest: SnapshotManifest,
    /// The artifacts, including the manifest's own file, in path order.
    pub artifacts: Vec<SnapshotArtifact>,
}

/// What a publication did.
///
/// A publication that replaced the reference succeeded even if its cleanup
/// afterwards did not: the two are reported apart so a successful publication
/// is never mistaken for a failed one, and an incomplete cleanup is never
/// mistaken for a clean success.
#[derive(Debug)]
pub enum PublicationOutcome {
    /// The reference was replaced and the retained generations were pruned.
    Published {
        /// The generation now published.
        generation: GenerationId,
        /// The generations removed by retention, oldest first.
        removed: Vec<GenerationId>,
    },
    /// The reference was replaced, but pruning the old generations failed.
    ///
    /// The publication is complete and verifiable; only the cleanup is
    /// incomplete, and the next publication retries it.
    PublishedWithCleanupFailure {
        /// The generation now published.
        generation: GenerationId,
        /// Why the cleanup failed.
        error: PublicationError,
    },
    /// The reference was replaced, but the requested durability was not
    /// established.
    ///
    /// Readers already observe the new generation; a machine crash could still
    /// lose it. The caller decides whether that is acceptable, and must not
    /// retry as if nothing had been published.
    PublishedUndurable {
        /// The generation now published.
        generation: GenerationId,
        /// Why durability could not be established.
        error: PublicationError,
    },
}

impl PublicationOutcome {
    /// The published generation.
    #[must_use]
    pub fn generation(&self) -> &GenerationId {
        match self {
            Self::Published { generation, .. }
            | Self::PublishedWithCleanupFailure { generation, .. }
            | Self::PublishedUndurable { generation, .. } => generation,
        }
    }
}

/// One generation of a distribution, pinned for a complete read.
///
/// The reference is resolved once, and the shared lock keeps retention from
/// removing the generation while it is held: a reader never observes a
/// mixture of two generations, and never loses the generation it is reading
/// because a concurrent publication pruned it.
#[derive(Debug)]
pub struct PinnedGeneration {
    directory: std::path::PathBuf,
    _lock: lock::ReaderLock,
}

impl PinnedGeneration {
    /// The immutable generation directory.
    #[must_use]
    pub fn directory(&self) -> &std::path::Path {
        &self.directory
    }
}

/// Resolves `output` to its current generation and pins it.
///
/// # Errors
///
/// Returns [`PublicationError`] when the reference names no generation or
/// cannot be locked.
pub fn pinned(output: &std::path::Path) -> Result<PinnedGeneration, PublicationError> {
    let layout = layout::Layout::new(output)?;
    let lock = lock::ReaderLock::acquire(layout.root())?;
    // Resolved under the shared lock, so the generation cannot be pruned
    // between resolution and use.
    let directory = std::fs::canonicalize(output).map_err(|source| PublicationError::Io {
        path: output.to_owned(),
        source,
    })?;
    let generations =
        std::fs::canonicalize(layout.generations()).map_err(|source| PublicationError::Io {
            path: layout.generations(),
            source,
        })?;
    if !directory.starts_with(&generations) || directory == generations {
        return Err(PublicationError::NoGeneration {
            path: output.to_owned(),
        });
    }
    Ok(PinnedGeneration {
        directory,
        _lock: lock,
    })
}
