//! The revision ledger: Git is the authority, and every identity stays distinct.
//!
//! The Registry keeps these identities apart, and never lets one stand for
//! another:
//!
//! | Identity | Meaning |
//! | --- | --- |
//! | `RevisionId` | A Git object name (the repository state) |
//! | Dataset digest | The canonical content of a Registry document |
//! | `ProposalId` | The intent submitted against a base revision |
//! | `SourceRevisionId` | One captured revision of an evidence source |
//! | `ObservationId` | One recorded probe observation |
//! | Snapshot digest | The published artifact's canonical content |
//!
//! A committed artifact never embeds the digest of itself: the snapshot
//! manifest records the dataset digest, and the dataset digest is computed
//! from the Registry document alone. There is no parallel database ledger:
//! `git log` is the history, and a report is a query over it.

mod diff;
mod manifest;
mod paths;

pub use diff::{ChangeAddress, ChangeSet, SemanticChange, diff};
pub use manifest::{
    ArtifactDigest, MANIFEST_VERSION, MAX_ARTIFACT_BYTES, ManifestError, RegistrySchemaVersion,
    SnapshotArtifact, SnapshotManifest, SnapshotManifestInput,
};
pub use paths::is_safe_relative_path;
