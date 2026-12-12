//! Narrow GitHub REST operations for opening a reviewable candidate PR.

use serde::Deserialize;
use serde::Serialize;

mod validation;
use validation::{parse_pull_request, valid_ref, valid_repository, valid_sha};

/// Credentials and endpoint configuration for the authorized GitHub app/token.
/// The token is intentionally neither serializable nor printable.
pub struct GitHubPrClient {
    client: reqwest::Client,
    token: String,
    api_origin: url::Url,
}

/// A pull request created by GitHub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullRequestLink {
    /// Pull request number.
    pub number: u64,
    /// HTML URL for human review.
    pub html_url: String,
}

#[derive(Serialize)]
struct CreatePullRequest<'a> {
    title: &'a str,
    head: &'a str,
    base: &'a str,
    body: &'a str,
    draft: bool,
}

#[derive(Deserialize)]
struct CreatedPullRequest {
    number: u64,
    html_url: String,
}

#[derive(Deserialize)]
struct RefResponse {
    object: RefObject,
}

#[derive(Deserialize)]
struct RefObject {
    sha: String,
}

#[derive(Serialize)]
struct CreateRef<'a> {
    r#ref: String,
    sha: &'a str,
}

/// Why a pull request request failed.
#[derive(Debug, thiserror::Error)]
pub enum GitHubPrError {
    /// API origin is not the official HTTPS GitHub API origin.
    #[error("GitHub API origin must be https://api.github.com")]
    InvalidOrigin,
    /// Repository, branch, title or base value is malformed.
    #[error("invalid GitHub pull request input")]
    InvalidInput,
    /// The request failed without exposing the credential or response body.
    #[error("GitHub pull request request failed with HTTP {0}")]
    HttpStatus(u16),
    /// Network transport failed; details are kept out of public errors.
    #[error("GitHub API transport failed")]
    Transport(#[source] reqwest::Error),
    /// A successful response was malformed.
    #[error("GitHub API returned an invalid pull request response")]
    Response(#[source] reqwest::Error),
}

impl GitHubPrClient {
    /// Builds a client for the official GitHub REST API.
    ///
    /// # Errors
    /// Returns an error if the origin or token is invalid or the HTTP client
    /// cannot be constructed.
    pub fn new(token: String, api_origin: url::Url) -> Result<Self, GitHubPrError> {
        if api_origin.scheme() != "https"
            || api_origin.host_str() != Some("api.github.com")
            || api_origin.path() != "/"
            || api_origin.query().is_some()
            || api_origin.fragment().is_some()
            || token.is_empty()
        {
            return Err(GitHubPrError::InvalidOrigin);
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(20))
            .user_agent("icr-contribution-bot")
            .build()
            .map_err(GitHubPrError::Transport)?;
        Ok(Self {
            client,
            token,
            api_origin,
        })
    }

    /// Creates a candidate branch at a commit already present in the remote.
    ///
    /// # Errors
    /// Returns an error if inputs are invalid, transport fails, or GitHub
    /// rejects the branch creation. It does not push local objects.
    pub async fn create_branch(
        &self,
        repository: &str,
        branch: &str,
        commit: &str,
    ) -> Result<(), GitHubPrError> {
        if !valid_repository(repository) || !valid_ref(branch) || !valid_sha(commit) {
            return Err(GitHubPrError::InvalidInput);
        }
        let endpoint = self
            .api_origin
            .join(&format!("repos/{repository}/git/refs"))
            .map_err(|_| GitHubPrError::InvalidInput)?;
        let response = self
            .client
            .post(endpoint.clone())
            .bearer_auth(&self.token)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .json(&CreateRef {
                r#ref: format!("refs/heads/{branch}"),
                sha: commit,
            })
            .send()
            .await
            .map_err(GitHubPrError::Transport)?;
        if !response.status().is_success() {
            let status = response.status();
            if status == reqwest::StatusCode::UNPROCESSABLE_ENTITY {
                // Another attempt may have created this ref concurrently. Treat
                // an identical ref as success; never silently reuse a branch
                // that points at a different candidate.
                let lookup = self
                    .api_origin
                    .join(&format!("repos/{repository}/git/ref/heads/{branch}"))
                    .map_err(|_| GitHubPrError::InvalidInput)?;
                let existing = self
                    .client
                    .get(lookup)
                    .bearer_auth(&self.token)
                    .header(reqwest::header::ACCEPT, "application/vnd.github+json")
                    .header("X-GitHub-Api-Version", "2022-11-28")
                    .send()
                    .await
                    .map_err(GitHubPrError::Transport)?;
                if existing.status().is_success() {
                    let existing: RefResponse =
                        existing.json().await.map_err(GitHubPrError::Response)?;
                    if existing.object.sha.eq_ignore_ascii_case(commit) {
                        return Ok(());
                    }
                    return Err(GitHubPrError::InvalidInput);
                }
            }
            return Err(GitHubPrError::HttpStatus(status.as_u16()));
        }
        Ok(())
    }

    /// Creates a draft or review-ready PR for an already-pushed candidate branch.
    ///
    /// The method never merges a PR. The head branch must already exist in the
    /// repository and candidate validation/review remain separate pipeline steps.
    ///
    /// # Errors
    /// Returns an error if inputs are invalid, transport fails, GitHub rejects
    /// the request, or the successful response is malformed.
    pub async fn create_pull_request(
        &self,
        repository: &str,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
        draft: bool,
    ) -> Result<PullRequestLink, GitHubPrError> {
        if !valid_repository(repository)
            || !valid_ref(head)
            || !valid_ref(base)
            || title.trim().is_empty()
            || title.len() > 256
            || body.len() > 65_536
        {
            return Err(GitHubPrError::InvalidInput);
        }
        let endpoint = self
            .api_origin
            .join(&format!("repos/{repository}/pulls"))
            .map_err(|_| GitHubPrError::InvalidInput)?;
        // Recover an already-created PR when a prior POST succeeded but its
        // response was lost. Branch and base together identify this candidate.
        let owner = repository
            .split_once('/')
            .map(|(owner, _)| owner)
            .ok_or(GitHubPrError::InvalidInput)?;
        let head_filter = format!("{owner}:{head}");
        let existing = self
            .client
            .get(endpoint.clone())
            .bearer_auth(&self.token)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .query(&[("state", "open"), ("head", &head_filter), ("base", base)])
            .send()
            .await
            .map_err(GitHubPrError::Transport)?;
        if !existing.status().is_success() {
            return Err(GitHubPrError::HttpStatus(existing.status().as_u16()));
        }
        let existing: Vec<CreatedPullRequest> =
            existing.json().await.map_err(GitHubPrError::Response)?;
        if let Some(pull) = existing.first() {
            if pull.number == 0 || !pull.html_url.starts_with("https://github.com/") {
                return Err(GitHubPrError::InvalidInput);
            }
            return Ok(PullRequestLink {
                number: pull.number,
                html_url: pull.html_url.clone(),
            });
        }
        let response = self
            .client
            .post(endpoint.clone())
            .bearer_auth(&self.token)
            .header(reqwest::header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .json(&CreatePullRequest {
                title,
                head,
                base,
                body,
                draft,
            })
            .send()
            .await
            .map_err(GitHubPrError::Transport)?;
        let status = response.status();
        if !status.is_success() {
            if status == reqwest::StatusCode::UNPROCESSABLE_ENTITY {
                // Close the check-then-create race. GitHub rejects a duplicate
                // open PR; the follow-up lookup recovers the winner.
                let existing = self
                    .client
                    .get(endpoint)
                    .bearer_auth(&self.token)
                    .header(reqwest::header::ACCEPT, "application/vnd.github+json")
                    .header("X-GitHub-Api-Version", "2022-11-28")
                    .query(&[("state", "open"), ("head", &head_filter), ("base", base)])
                    .send()
                    .await
                    .map_err(GitHubPrError::Transport)?;
                if existing.status().is_success() {
                    let existing: Vec<CreatedPullRequest> =
                        existing.json().await.map_err(GitHubPrError::Response)?;
                    if let Some(pull) = existing.first() {
                        return parse_pull_request(pull.number, &pull.html_url);
                    }
                }
            }
            return Err(GitHubPrError::HttpStatus(status.as_u16()));
        }
        let pull: CreatedPullRequest = response.json().await.map_err(GitHubPrError::Response)?;
        parse_pull_request(pull.number, &pull.html_url)
    }
}
