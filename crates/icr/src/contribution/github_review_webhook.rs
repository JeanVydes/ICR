//! Authenticated GitHub review events bound to published candidate commits.

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    identity::CandidateId,
    maintenance::{DeliveryAdmission, SqliteTaskStore},
};

type HmacSha256 = Hmac<Sha256>;

/// Authenticated review event verified against its published candidate commit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PullRequestReviewWebhook {
    /// Repository in `owner/name` form.
    pub repository: String,
    /// GitHub delivery identity.
    pub delivery: String,
    /// Pull request number.
    pub pull_request: u64,
    /// Exact reviewed head commit.
    pub head: String,
    /// Exact target base commit.
    pub base: String,
    /// Candidate whose commit was reviewed.
    pub candidate: CandidateId,
    /// GitHub authenticated reviewer login.
    pub reviewer: String,
    /// GitHub review state.
    pub state: String,
    /// Event action.
    pub action: String,
    /// Stable GitHub review identity.
    pub review_id: u64,
    /// Timestamp ordering updates and revocations for this review.
    pub updated_at_ms: i64,
    /// SHA-256 of the authenticated payload.
    pub payload_digest: [u8; 32],
}

#[derive(Deserialize)]
struct Envelope {
    action: String,
    number: u64,
    repository: Repository,
    pull_request: PullRequest,
    review: Review,
}
#[derive(Deserialize)]
struct Repository {
    full_name: String,
}
#[derive(Deserialize)]
struct PullRequest {
    head: Commit,
    base: Commit,
    body: Option<String>,
    user: User,
}
#[derive(Deserialize)]
struct Commit {
    sha: String,
}
#[derive(Deserialize)]
struct Review {
    id: u64,
    commit_id: String,
    state: String,
    submitted_at: Option<String>,
    updated_at: Option<String>,
    user: User,
}
#[derive(Deserialize)]
struct User {
    login: String,
}

/// Authenticates and durably admits a GitHub pull request review event.
///
/// # Errors
/// Returns an error when the signature, allowlists, candidate binding, or
/// durable delivery admission is invalid.
#[allow(
    clippy::too_many_arguments,
    reason = "the webhook admission boundary validates each independent GitHub trust input"
)]
pub fn ingest_pull_request_review(
    store: &SqliteTaskStore,
    body: &[u8],
    event_type: &str,
    signature: &str,
    delivery: &str,
    secret: &[u8],
    allowed_repositories: &[String],
    allowed_reviewers: &[String],
) -> Result<(PullRequestReviewWebhook, DeliveryAdmission), String> {
    let event = authenticate(
        body,
        event_type,
        signature,
        delivery,
        secret,
        allowed_repositories,
        allowed_reviewers,
    )?;
    if !store
        .candidate_ref_matches(
            &event.repository,
            &event.head,
            &event.base,
            &event.candidate.base,
            &event.candidate.digest.to_hex(),
        )
        .map_err(|_| "candidate commit binding could not be checked")?
    {
        return Err("pull request head is not bound to the admitted candidate".to_owned());
    }
    let admission = store
        .record_github_review(
            &event.delivery,
            &event.payload_digest,
            &event.repository,
            event.pull_request,
            event.review_id,
            &event.head,
            &event.base,
            &event.candidate.base,
            &event.candidate.digest.to_hex(),
            &event.reviewer,
            &event.state,
            event.updated_at_ms,
        )
        .map_err(|_| "review delivery could not be persisted")?;
    Ok((event, admission))
}

fn authenticate(
    body: &[u8],
    event_type: &str,
    signature: &str,
    delivery: &str,
    secret: &[u8],
    allowed_repositories: &[String],
    allowed_reviewers: &[String],
) -> Result<PullRequestReviewWebhook, String> {
    if body.is_empty()
        || body.len() > 1_048_576
        || secret.is_empty()
        || event_type != "pull_request_review"
    {
        return Err("unsupported GitHub review event".to_owned());
    }
    verify_signature(body, signature, secret)?;
    if delivery.is_empty() || delivery.len() > 128 || !delivery.bytes().all(is_header_byte) {
        return Err("invalid GitHub delivery identity".to_owned());
    }
    let event: Envelope = serde_json::from_slice(body).map_err(|_| "invalid review payload")?;
    if !allowed_repositories
        .iter()
        .any(|repo| repo == &event.repository.full_name)
    {
        return Err("GitHub repository is not allowlisted".to_owned());
    }
    if !allowed_reviewers
        .iter()
        .any(|name| name.eq_ignore_ascii_case(&event.review.user.login))
    {
        return Err("GitHub reviewer is not allowlisted".to_owned());
    }
    if event.number == 0
        || !matches!(event.action.as_str(), "submitted" | "edited" | "dismissed")
        || !matches!(
            event.review.state.as_str(),
            "approved" | "changes_requested" | "dismissed"
        )
        || event.review.user.login.is_empty()
        || event.review.id == 0
        || event
            .review
            .user
            .login
            .eq_ignore_ascii_case(&event.pull_request.user.login)
        || !valid_sha(&event.pull_request.head.sha)
        || !valid_sha(&event.pull_request.base.sha)
        || event.review.commit_id != event.pull_request.head.sha
    {
        return Err("review is not independent or does not cover the current head".to_owned());
    }
    let candidate = parse_candidate(event.pull_request.body.as_deref().unwrap_or(""))?;
    let updated_at_ms = event
        .review
        .updated_at
        .as_deref()
        .or(event.review.submitted_at.as_deref())
        .ok_or_else(|| "review update timestamp is missing".to_owned())?
        .parse::<jiff::Timestamp>()
        .map_err(|_| "review update timestamp is invalid")?
        .as_millisecond();
    let base: crate::identity::RevisionId = event
        .pull_request
        .base
        .sha
        .parse()
        .map_err(|_| "invalid candidate base")?;
    if candidate.base != base {
        return Err("candidate base does not match pull request base".to_owned());
    }
    Ok(PullRequestReviewWebhook {
        repository: event.repository.full_name,
        delivery: delivery.to_owned(),
        pull_request: event.number,
        head: event.pull_request.head.sha,
        base: event.pull_request.base.sha,
        candidate,
        reviewer: event.review.user.login,
        state: event.review.state,
        action: event.action,
        payload_digest: Sha256::digest(body).into(),
        review_id: event.review.id,
        updated_at_ms,
    })
}

fn parse_candidate(body: &str) -> Result<CandidateId, String> {
    let value = body
        .lines()
        .find_map(|line| line.strip_prefix("ICR candidate identity: "))
        .ok_or_else(|| "pull request does not identify an ICR candidate".to_owned())?;
    let (base, digest) = value
        .split_once('@')
        .ok_or_else(|| "candidate identity is malformed".to_owned())?;
    Ok(CandidateId::new(
        base.parse().map_err(|_| "candidate base is malformed")?,
        digest
            .parse()
            .map_err(|_| "candidate digest is malformed")?,
    ))
}

fn verify_signature(body: &[u8], signature: &str, secret: &[u8]) -> Result<(), String> {
    let hex = signature
        .strip_prefix("sha256=")
        .ok_or_else(|| "invalid GitHub signature".to_owned())?;
    if hex.len() != 64 {
        return Err("invalid GitHub signature".to_owned());
    }
    let mut expected = [0_u8; 32];
    for (index, pair) in hex.as_bytes().chunks_exact(2).enumerate() {
        let byte = u8::from_str_radix(
            std::str::from_utf8(pair).map_err(|_| "invalid GitHub signature")?,
            16,
        )
        .map_err(|_| "invalid GitHub signature".to_owned())?;
        *expected
            .get_mut(index)
            .ok_or_else(|| "invalid GitHub signature".to_owned())? = byte;
    }
    let mut mac =
        HmacSha256::new_from_slice(secret).map_err(|_| "invalid GitHub signature".to_owned())?;
    mac.update(body);
    mac.verify_slice(&expected)
        .map_err(|_| "invalid GitHub signature".to_owned())
}

fn valid_sha(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
fn is_header_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}

#[cfg(test)]
#[path = "github_review_webhook/tests.rs"]
mod tests;
