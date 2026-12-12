//! Authentication and validation of GitHub pull-request webhook deliveries.

use hmac::{Hmac, Mac};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::maintenance::{DeliveryAdmission, SqliteTaskStore, StoreError};

type HmacSha256 = Hmac<Sha256>;

/// A validated pull-request event supplied by GitHub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestWebhook {
    /// Repository in `owner/name` form.
    pub repository: String,
    /// GitHub delivery identity.
    pub delivery: String,
    /// Pull request number.
    pub number: u64,
    /// Immutable head commit.
    pub head: String,
    /// Immutable base commit.
    pub base: String,
    /// Author login.
    pub actor: String,
    /// Event action (`opened`, `synchronize`, etc.).
    pub action: String,
    /// SHA-256 of the authenticated raw payload, for durable replay checks.
    pub payload_digest: [u8; 32],
}

/// Authentication and payload validation failures.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WebhookError {
    /// Signature header is malformed or does not authenticate these bytes.
    #[error("GitHub webhook signature is invalid")]
    Signature,
    /// The event id is absent or malformed.
    #[error("GitHub delivery identity is invalid")]
    Delivery,
    /// The repository is not explicitly authorized for this endpoint.
    #[error("GitHub repository is not allowed")]
    Repository,
    /// The body is malformed or does not describe a supported pull request event.
    #[error("GitHub pull-request payload is invalid")]
    Payload,
}

/// Failure authenticating or transactionally admitting a webhook task.
#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    /// Authentication, allowlist or payload validation failed.
    #[error(transparent)]
    Webhook(#[from] WebhookError),
    /// Durable delivery and task admission failed.
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Authenticates a pull-request webhook and atomically enqueues its task.
///
/// This function is the trusted handler to call after the HTTP ingress has
/// bounded the body and extracted `X-GitHub-Event`, `X-Hub-Signature-256`, and
/// `X-GitHub-Delivery`. Delivery replay persistence and task insertion share a
/// single SQLite transaction.
///
/// # Errors
/// Returns an error for invalid signatures, repositories, payloads or storage.
pub fn ingest_pull_request(
    store: &SqliteTaskStore,
    body: &[u8],
    event_type: &str,
    signature: &str,
    delivery: &str,
    secret: &[u8],
    allowed_repositories: &[String],
) -> Result<(PullRequestWebhook, DeliveryAdmission), IngestError> {
    let event = authenticate_pull_request(
        body,
        event_type,
        signature,
        delivery,
        secret,
        allowed_repositories,
    )?;
    let base = event.base.parse().map_err(|_| WebhookError::Payload)?;
    let task_id = format!("github/{}/{}", event.repository, event.delivery);
    let task_payload = serde_json::json!({
        "kind": "github_pull_request",
        "repository": &event.repository,
        "delivery": &event.delivery,
        "number": event.number,
        "head": &event.head,
        "base": &event.base,
        "actor": &event.actor,
        "action": &event.action,
    });
    let admission = store.admit_delivery_with_payload(
        &event.delivery,
        &event.payload_digest,
        &task_id,
        Some(base),
        Some(task_payload),
    )?;
    Ok((event, admission))
}

#[derive(Deserialize)]
struct Envelope {
    action: String,
    number: u64,
    repository: Repository,
    pull_request: PullRequest,
}

#[derive(Deserialize)]
struct Repository {
    full_name: String,
}

#[derive(Deserialize)]
struct PullRequest {
    head: Commit,
    base: Commit,
    user: User,
}

#[derive(Deserialize)]
struct Commit {
    sha: String,
}

#[derive(Deserialize)]
struct User {
    login: String,
}

/// Authenticates raw bytes and validates the supported GitHub event envelope.
///
/// The caller must provide an explicit allowlist and a webhook secret obtained
/// from the deployment secret store. The returned object is safe to hand to
/// the delivery store; it is not a review or integration authorization.
///
/// # Errors
/// Returns an error when authentication fails, the repository is not
/// allowlisted, or the bounded payload is malformed.
pub fn authenticate_pull_request(
    body: &[u8],
    event_type: &str,
    signature: &str,
    delivery: &str,
    secret: &[u8],
    allowed_repositories: &[String],
) -> Result<PullRequestWebhook, WebhookError> {
    if body.is_empty() || body.len() > 1_048_576 || secret.is_empty() {
        return Err(WebhookError::Payload);
    }
    if event_type != "pull_request" {
        return Err(WebhookError::Payload);
    }
    verify_signature(body, signature, secret)?;
    if delivery.is_empty() || delivery.len() > 128 || !delivery.bytes().all(is_header_byte) {
        return Err(WebhookError::Delivery);
    }
    let parsed: Envelope = serde_json::from_slice(body).map_err(|_| WebhookError::Payload)?;
    if !allowed_repositories
        .iter()
        .any(|repo| repo == &parsed.repository.full_name)
    {
        return Err(WebhookError::Repository);
    }
    if !matches!(
        parsed.action.as_str(),
        "opened" | "synchronize" | "reopened" | "ready_for_review"
    ) || parsed.number == 0
        || !valid_sha(&parsed.pull_request.head.sha)
        || !valid_sha(&parsed.pull_request.base.sha)
        || parsed.pull_request.user.login.is_empty()
    {
        return Err(WebhookError::Payload);
    }
    Ok(PullRequestWebhook {
        repository: parsed.repository.full_name,
        delivery: delivery.to_owned(),
        number: parsed.number,
        head: parsed.pull_request.head.sha,
        base: parsed.pull_request.base.sha,
        actor: parsed.pull_request.user.login,
        action: parsed.action,
        payload_digest: Sha256::digest(body).into(),
    })
}

fn verify_signature(body: &[u8], signature: &str, secret: &[u8]) -> Result<(), WebhookError> {
    let Some(hex) = signature.strip_prefix("sha256=") else {
        return Err(WebhookError::Signature);
    };
    if hex.len() != 64 {
        return Err(WebhookError::Signature);
    }
    let mut expected = [0_u8; 32];
    for (index, pair) in hex.as_bytes().chunks_exact(2).enumerate() {
        let high = decode_nibble(pair.first().copied()).ok_or(WebhookError::Signature)?;
        let low = decode_nibble(pair.get(1).copied()).ok_or(WebhookError::Signature)?;
        let Some(byte) = expected.get_mut(index) else {
            return Err(WebhookError::Signature);
        };
        *byte = (high << 4) | low;
    }
    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| WebhookError::Signature)?;
    mac.update(body);
    mac.verify_slice(&expected)
        .map_err(|_| WebhookError::Signature)
}

fn decode_nibble(byte: Option<u8>) -> Option<u8> {
    match byte? {
        b'0'..=b'9' => byte?.checked_sub(b'0'),
        b'a'..=b'f' => byte?.checked_sub(b'a')?.checked_add(10),
        b'A'..=b'F' => byte?.checked_sub(b'A')?.checked_add(10),
        _ => None,
    }
}

fn valid_sha(sha: &str) -> bool {
    sha.len() == 40 && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_header_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}
