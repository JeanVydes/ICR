use super::{GitHubPrError, PullRequestLink};

pub(super) fn parse_pull_request(
    number: u64,
    html_url: &str,
) -> Result<PullRequestLink, GitHubPrError> {
    let parsed = url::Url::parse(html_url).map_err(|_| GitHubPrError::InvalidInput)?;
    if number == 0 || parsed.scheme() != "https" || parsed.host_str() != Some("github.com") {
        return Err(GitHubPrError::InvalidInput);
    }
    Ok(PullRequestLink {
        number,
        html_url: html_url.to_owned(),
    })
}

pub(super) fn valid_repository(repository: &str) -> bool {
    let mut parts = repository.split('/');
    matches!((parts.next(), parts.next(), parts.next()), (Some(owner), Some(name), None)
        if valid_segment(owner) && valid_segment(name))
}

pub(super) fn valid_ref(reference: &str) -> bool {
    !reference.is_empty()
        && reference.len() <= 255
        && reference
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'/' | b'.'))
        && !reference.contains("..")
        && !reference.starts_with('/')
        && !reference.ends_with('/')
}

pub(super) fn valid_sha(sha: &str) -> bool {
    sha.len() == 40 && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment.len() <= 100
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
