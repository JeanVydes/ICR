use crate::identity::RevisionId;
use rusqlite::{OptionalExtension, params};

use super::{DeliveryAdmission, SqliteTaskStore, StoreError};

impl SqliteTaskStore {
    /// Atomically tracks a signed review delivery and updates its durable review state.
    ///
    /// # Errors
    /// Returns an error for malformed input, missing candidate binding, or SQLite failure.
    #[allow(
        clippy::too_many_arguments,
        reason = "the transaction binds every authenticated review field atomically"
    )]
    pub fn record_github_review(
        &self,
        delivery: &str,
        fingerprint: &[u8],
        repo: &str,
        pr: u64,
        review: u64,
        head: &str,
        base: &str,
        candidate_base: &RevisionId,
        digest: &str,
        reviewer: &str,
        state: &str,
        updated_at_ms: i64,
    ) -> Result<DeliveryAdmission, StoreError> {
        if delivery.is_empty()
            || delivery.len() > 128
            || fingerprint.len() != 32
            || pr == 0
            || review == 0
            || i64::try_from(pr).is_err()
            || i64::try_from(review).is_err()
            || head.len() != 40
            || base.len() != 40
            || digest.len() != 64
            || reviewer.is_empty()
            || reviewer.len() > 100
            || !matches!(state, "approved" | "changes_requested" | "dismissed")
            || updated_at_ms < 0
        {
            return Err(StoreError::InvalidInput("GitHub review is malformed"));
        }
        self.with_tx(|tx| {
            let bound: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM github_candidate_refs WHERE repository=?1 AND head_sha=?2 AND base_sha=?3 AND candidate_base=?4 AND candidate_digest=?5)",
                params![repo, head, base, candidate_base.to_string(), digest], |row| row.get(0),
            )?;
            if !bound { return Err(StoreError::InvalidInput("review does not match an admitted candidate ref")); }
            let old: Option<Vec<u8>> = tx.query_row(
                "SELECT fingerprint FROM webhook_deliveries WHERE delivery_id=?1", [delivery], |row| row.get(0),
            ).optional()?;
            if let Some(old) = old { return Ok(if old == fingerprint { DeliveryAdmission::Duplicate } else { DeliveryAdmission::Conflict }); }
            tx.execute(
                "INSERT INTO webhook_deliveries(delivery_id,fingerprint,task_id) VALUES (?1,?2,?3)",
                params![delivery, fingerprint, format!("github-review/{repo}/{pr}/{delivery}")],
            )?;
            tx.execute(
                "INSERT INTO github_review_events(repository,pull_request,review_id,delivery_id,head_sha,base_sha,candidate_base,candidate_digest,reviewer,state,updated_at_ms)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
                 ON CONFLICT(repository,pull_request,review_id) DO UPDATE SET delivery_id=excluded.delivery_id,
                 head_sha=excluded.head_sha,base_sha=excluded.base_sha,candidate_base=excluded.candidate_base,
                 candidate_digest=excluded.candidate_digest,reviewer=excluded.reviewer,state=excluded.state,updated_at_ms=excluded.updated_at_ms
                 WHERE excluded.updated_at_ms > github_review_events.updated_at_ms
                    OR (excluded.updated_at_ms = github_review_events.updated_at_ms
                        AND excluded.state != 'approved'
                        AND github_review_events.state = 'approved')",
                params![repo, i64::try_from(pr).map_err(|_| StoreError::InvalidInput("PR out of range"))?,
                    i64::try_from(review).map_err(|_| StoreError::InvalidInput("review out of range"))?, delivery,
                    head, base, candidate_base.to_string(), digest, reviewer, state, updated_at_ms],
            )?;
            Ok(DeliveryAdmission::Admitted)
        })
    }

    /// Lists authenticated reviewers whose latest review approves this exact candidate.
    ///
    /// # Errors
    /// Returns an error when SQLite fails or the pull request number is out of range.
    #[allow(
        clippy::too_many_arguments,
        reason = "the lookup key includes the exact pull request and candidate identity"
    )]
    pub fn approved_github_reviewers(
        &self,
        repo: &str,
        pr: u64,
        head: &str,
        base: &str,
        candidate_base: &RevisionId,
        digest: &str,
    ) -> Result<Vec<String>, StoreError> {
        let connection = self.connect()?;
        let mut statement = connection.prepare(
            "SELECT reviewer,state,head_sha,base_sha,candidate_base,candidate_digest,updated_at_ms FROM github_review_events
             WHERE repository=?1 AND pull_request=?2 ORDER BY updated_at_ms DESC,review_id DESC",
        )?;
        let mut rows = statement.query(params![
            repo,
            i64::try_from(pr).map_err(|_| StoreError::InvalidInput("PR out of range"))?
        ])?;
        let mut latest_by_reviewer =
            std::collections::BTreeMap::<String, (i64, bool, String)>::new();
        while let Some(row) = rows.next()? {
            let reviewer: String = row.get(0)?;
            let state: String = row.get(1)?;
            let recorded_head: String = row.get(2)?;
            let recorded_base: String = row.get(3)?;
            let recorded_identity_base: String = row.get(4)?;
            let recorded_digest: String = row.get(5)?;
            let updated_at_ms: i64 = row.get(6)?;
            let eligible = state == "approved"
                && recorded_head == head
                && recorded_base == base
                && recorded_identity_base == candidate_base.to_string()
                && recorded_digest == digest;
            let key = reviewer.to_ascii_lowercase();
            match latest_by_reviewer.get_mut(&key) {
                Some((latest, all_eligible, _)) if updated_at_ms == *latest => {
                    *all_eligible &= eligible;
                }
                Some((latest, all_eligible, latest_name)) if updated_at_ms > *latest => {
                    *latest = updated_at_ms;
                    *all_eligible = eligible;
                    *latest_name = reviewer;
                }
                None => {
                    latest_by_reviewer.insert(key, (updated_at_ms, eligible, reviewer));
                }
                Some(_) => {}
            }
        }
        Ok(latest_by_reviewer
            .into_values()
            .filter_map(|(_, eligible, reviewer)| eligible.then_some(reviewer))
            .collect())
    }
}
