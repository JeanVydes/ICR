//! Bounded retention of published generations, and reclaiming debris.
//!
//! Nothing here runs before the publication reference has been replaced: the
//! generation a reader can reach is never a candidate for removal. Retention
//! keeps the newest [`RETAINED_GENERATIONS`] generation directories, so the
//! disk use of a repeatedly published output stays bounded, and the staging
//! area of earlier attempts is reclaimed under the publisher lock.

use super::{
    Durability, GenerationId, PublicationError, PublicationOutcome, durability::sync_directory,
    layout::Layout,
};

/// How many generations are kept, including the published one.
pub const RETAINED_GENERATIONS: usize = 3;

/// Removes the staging directories of earlier attempts.
///
/// The publisher lock is held, so no other publisher is active and every entry
/// is the debris of a crash or a failed attempt.
pub(super) fn reclaim_staging(layout: &Layout) -> Result<(), PublicationError> {
    let directory = layout.staging();
    let entries = std::fs::read_dir(&directory).map_err(|source| PublicationError::Io {
        path: directory.clone(),
        source,
    })?;
    for entry in entries {
        let entry = entry.map_err(|source| PublicationError::Io {
            path: directory.clone(),
            source,
        })?;
        super::publish::remove_entry(&entry.path())?;
    }
    Ok(())
}

/// Keeps the newest [`RETAINED_GENERATIONS`] generations and reports the
/// cleanup's outcome.
pub(super) fn retain(
    layout: &Layout,
    published: &GenerationId,
    durability: Durability,
) -> PublicationOutcome {
    match retain_generations(layout, published, durability) {
        Ok(removed) => PublicationOutcome::Published {
            generation: published.clone(),
            removed,
        },
        Err(error) => PublicationOutcome::PublishedWithCleanupFailure {
            generation: published.clone(),
            error,
        },
    }
}

/// Removes the oldest generations beyond the retained bound.
///
/// The published generation is never a candidate, whatever its name: a clock
/// that went backwards must not make the newest publication look oldest.
fn retain_generations(
    layout: &Layout,
    published: &GenerationId,
    durability: Durability,
) -> Result<Vec<GenerationId>, PublicationError> {
    let mut generations: Vec<GenerationId> = list_generations(layout)?
        .into_iter()
        .filter(|id| id != published)
        .collect();
    // Oldest first: names sort in publication order, so the front is the
    // oldest. Removing from the front keeps the newest rollback generations.
    generations.sort();
    let mut removed = Vec::new();
    // One slot is the published generation.
    let excess = generations
        .len()
        .saturating_sub(RETAINED_GENERATIONS.saturating_sub(1));
    for id in generations.into_iter().take(excess) {
        let path = layout.generation(&id);
        std::fs::remove_dir_all(&path).map_err(|source| PublicationError::Io {
            path: path.clone(),
            source,
        })?;
        removed.push(id);
    }
    if !removed.is_empty() && durability.requires_sync() {
        sync_directory(&layout.generations()).map_err(|source| PublicationError::Io {
            path: layout.generations(),
            source,
        })?;
    }
    Ok(removed)
}

/// The generation directories currently present.
fn list_generations(layout: &Layout) -> Result<Vec<GenerationId>, PublicationError> {
    let directory = layout.generations();
    let entries = std::fs::read_dir(&directory).map_err(|source| PublicationError::Io {
        path: directory.clone(),
        source,
    })?;
    let mut generations = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| PublicationError::Io {
            path: directory.clone(),
            source,
        })?;
        if entry.path().is_dir() {
            if let Ok(id) = GenerationId::new(entry.file_name().to_string_lossy().into_owned()) {
                generations.push(id);
            }
        }
    }
    Ok(generations)
}
