//! Durable candidate commit bindings for GitHub publication and webhook review.

use crate::{identity::RevisionId, maintenance::sqlite::SqliteTaskStore};
use rusqlite::{OptionalExtension, params};

use super::{DeliveryAdmission, StoreError};

impl SqliteTaskStore {
    /// Binds an admitted candidate to the exact commit pushed for its GitHub PR.
    ///
    /// # Errors
    /// Returns an error when input is malformed or SQLite fails.
    pub fn admit_candidate_ref(
        &self,
        repository: &str,
        branch: &str,
        head_sha: &str,
        base_sha: &str,
        candidate_base: &RevisionId,
        candidate_digest: &str,
    ) -> Result<DeliveryAdmission, StoreError> {
        let mut repository_parts = repository.split('/');
        let valid_repository = matches!(
            (repository_parts.next(), repository_parts.next(), repository_parts.next()),
            (Some(owner), Some(name), None)
                if !owner.is_empty() && !name.is_empty()
                    && owner.len() <= 100 && name.len() <= 100
                    && owner.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                    && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        );
        if !valid_repository
            || branch.is_empty()
            || branch.len() > 255
            || !branch
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'/' | b'.'))
            || !valid_sha(head_sha)
            || !valid_sha(base_sha)
            || !valid_digest(candidate_digest)
            || branch != format!("icr/candidate-{candidate_digest}")
        {
            return Err(StoreError::InvalidInput(
                "candidate GitHub reference is malformed",
            ));
        }
        self.with_tx(|tx| {
            let candidate_exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM proposal_admissions WHERE base_revision=?1 AND candidate_digest=?2)",
                params![candidate_base.to_string(), candidate_digest],
                |row| row.get(0),
            )?;
            if !candidate_exists {
                return Err(StoreError::InvalidInput(
                    "candidate must be durably admitted before publication",
                ));
            }
            let existing: Option<(String, String, String, String)> = tx.query_row(
                "SELECT head_sha,base_sha,candidate_base,candidate_digest FROM github_candidate_refs WHERE repository=?1 AND branch=?2",
                params![repository, branch],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            ).optional()?;
            if let Some((known_head, known_base, known_candidate_base, known_digest)) = existing {
                return Ok(if known_head == head_sha && known_base == base_sha
                    && known_candidate_base == candidate_base.to_string()
                    && known_digest == candidate_digest
                { DeliveryAdmission::Duplicate } else { DeliveryAdmission::Conflict });
            }
            tx.execute(
                "INSERT INTO github_candidate_refs(repository,branch,head_sha,base_sha,candidate_base,candidate_digest) VALUES (?1,?2,?3,?4,?5,?6)",
                params![repository, branch, head_sha, base_sha, candidate_base.to_string(), candidate_digest],
            )?;
            Ok(DeliveryAdmission::Admitted)
        })
    }

    /// Matches a webhook PR commit pair to a durably published candidate.
    ///
    /// # Errors
    /// Returns an error when SQLite fails.
    pub fn candidate_ref_matches(
        &self,
        repository: &str,
        head_sha: &str,
        base_sha: &str,
        candidate_base: &RevisionId,
        candidate_digest: &str,
    ) -> Result<bool, StoreError> {
        self.with_tx(|tx| tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM github_candidate_refs WHERE repository=?1 AND head_sha=?2 AND base_sha=?3 AND candidate_base=?4 AND candidate_digest=?5)",
            params![repository, head_sha, base_sha, candidate_base.to_string(), candidate_digest],
            |row| row.get(0),
        ).map_err(StoreError::from))
    }
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_sha(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
