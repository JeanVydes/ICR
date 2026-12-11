//! Where a publication lives, and how its reference is replaced.
//!
//! A publication never mutates a published distribution. It writes each
//! distribution into its own immutable *generation* directory, then replaces a
//! single *reference* (the output path, a symbolic link) in one atomic rename.
//! A reader therefore resolves either the complete previous generation or the
//! complete new one, never a mixture, and no failure can remove the generation
//! the reference still names.
//!
//! ```text
//! parent/
//!   dist -> .dist.icr/generations/<generation>   the reference
//!   .dist.icr/
//!     publish.lock                               exclusive publisher lock
//!     generations/<generation>/manifest.json     immutable generations
//!     generations/<generation>/registry.json
//!     staging/<generation>/                      in-progress writes
//! ```
//!
//! Every name below the publication root is either fixed and protected by the
//! lock (`publish.lock`) or unique per attempt (`staging/<generation>`), so two
//! publishers can never share a staging identity even before the lock is taken.

use std::path::{Path, PathBuf};

use super::PublicationError;

/// One immutable published generation.
///
/// A generation's identity sorts in publication order: it begins with the
/// zero-padded nanosecond timestamp of its creation, so the newest generation
/// is the greatest name. It is not part of any published artifact's bytes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GenerationId(String);

impl GenerationId {
    /// The longest accepted generation identity.
    const MAX_BYTES: usize = 128;

    /// Validates an existing generation identity.
    ///
    /// # Errors
    ///
    /// Returns [`PublicationError::InvalidReference`] unless it is a non-empty
    /// string of ASCII letters, digits and `-`.
    pub fn new(value: impl Into<String>) -> Result<Self, PublicationError> {
        let value = value.into();
        let valid = !value.is_empty()
            && value.len() <= Self::MAX_BYTES
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        if valid {
            Ok(Self(value))
        } else {
            Err(PublicationError::InvalidReference {
                path: PathBuf::from(value),
            })
        }
    }

    /// A fresh identity, unique across processes and attempts.
    ///
    /// It combines the wall-clock time (for ordering and retention), the
    /// process identity and a process-wide counter, so two attempts in one
    /// process or two processes in one nanosecond still differ.
    #[must_use]
    pub fn fresh() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        Self(format!("{nanos:020}-{}-{serial:04}", std::process::id()))
    }

    /// The identity as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for GenerationId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The paths of one publication.
#[derive(Clone, Debug)]
pub(crate) struct Layout {
    output: PathBuf,
    parent: PathBuf,
    root: PathBuf,
}

impl Layout {
    /// The layout publishing to `output`, which becomes the reference.
    ///
    /// # Errors
    ///
    /// Returns [`PublicationError::InvalidOutput`] when `output` has no file
    /// name to publish under.
    pub(crate) fn new(output: &Path) -> Result<Self, PublicationError> {
        let Some(name) = output.file_name() else {
            return Err(PublicationError::InvalidOutput {
                path: output.to_owned(),
            });
        };
        let parent = output.parent().unwrap_or_else(|| Path::new(".")).to_owned();
        let root = parent.join(format!(".{}.icr", name.to_string_lossy()));
        Ok(Self {
            output: output.to_owned(),
            parent,
            root,
        })
    }

    /// Creates the parent and the publication root.
    pub(crate) fn ensure(&self) -> Result<(), PublicationError> {
        for directory in [
            &self.parent,
            &self.root,
            &self.generations(),
            &self.staging(),
        ] {
            std::fs::create_dir_all(directory).map_err(|source| PublicationError::Io {
                path: directory.clone(),
                source,
            })?;
        }
        Ok(())
    }

    /// The output path, which is the reference readers follow.
    pub(crate) fn reference(&self) -> &Path {
        &self.output
    }

    /// The directory holding the lock, the generations and the staging area.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// The directory of immutable generations.
    pub(crate) fn generations(&self) -> PathBuf {
        self.root.join("generations")
    }

    /// The directory of in-progress writes.
    pub(crate) fn staging(&self) -> PathBuf {
        self.root.join("staging")
    }

    /// The directory of one generation.
    pub(crate) fn generation(&self, id: &GenerationId) -> PathBuf {
        self.generations().join(id.as_str())
    }

    /// The staging directory of one attempt.
    pub(crate) fn staging_of(&self, id: &GenerationId) -> PathBuf {
        self.staging().join(id.as_str())
    }

    /// The reference's target for one generation, relative to the parent.
    ///
    /// Relative, so the reference keeps working when the published tree is
    /// moved or copied, and short, so no rename can fail on a path limit.
    pub(crate) fn relative_target(&self, id: &GenerationId) -> PathBuf {
        let name = self.root.file_name().unwrap_or(self.root.as_os_str());
        Path::new(name).join("generations").join(id.as_str())
    }

    /// The parent directory, whose entries the reference belongs to.
    pub(crate) fn parent(&self) -> &Path {
        &self.parent
    }
}

/// The temporary name of a reference entry for generation `id`.
///
/// It is a sibling of the reference, so replacing the reference is a rename
/// within one directory and therefore atomic.
pub(crate) fn reference_name(reference: &Path, id: &GenerationId) -> String {
    let name = reference
        .file_name()
        .map_or_else(|| "dist".into(), |name| name.to_string_lossy());
    format!(".{name}.{}.ref", id.as_str())
}
