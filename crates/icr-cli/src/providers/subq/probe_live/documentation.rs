//! Bounded retrieval of relevant official `SubQ` documentation pages.

use super::{LiveProbeReport, SubqProbeError};
use base64::Engine as _;
use futures_util::StreamExt;
use sha2::{Digest as _, Sha256};
use std::time::Duration;
use url::Url;

const DOCS_INDEX: &str = "https://docs.subq.ai/";
const BODY_LIMIT: usize = 1_048_576;
const LINK_LIMIT: usize = 512;
const HREF_LIMIT: usize = 2_048;
const PAGE_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Copy)]
struct PageKind {
    id: &'static str,
    matches: &'static [&'static str],
}

impl PageKind {
    const fn new(id: &'static str, matches: &'static [&'static str]) -> Self {
        Self { id, matches }
    }
}

const PAGE_KINDS: [PageKind; 6] = [
    PageKind::new("chat", &["chat-completions", "chat-completion", "/chat"]),
    PageKind::new("responses", &["responses"]),
    PageKind::new("systemone", &["systemone", "system-one"]),
    PageKind::new("files", &["files-api", "/files"]),
    PageKind::new("auth", &["authentication", "api-keys", "/auth"]),
    PageKind::new(
        "structured-output",
        &[
            "structured-output",
            "structured_output",
            "json-schema",
            "response-format",
        ],
    ),
];

/// Fetches the official docs index and at most one matching page per surface.
/// Requests carry no credential and never follow redirects.
///
/// # Errors
///
/// Returns an error when transport fails or a response exceeds the 1 MiB bound.
pub async fn probe_subq_documentation() -> Result<Vec<LiveProbeReport>, SubqProbeError> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(PAGE_TIMEOUT)
        .build()
        .map_err(|_| SubqProbeError::Transport)?;
    let index_url = Url::parse(DOCS_INDEX).map_err(|_| SubqProbeError::Transport)?;
    if !allowed_url(&index_url) {
        return Err(SubqProbeError::Transport);
    }
    let (index_report, index_bytes) =
        fetch_page(&client, PageKind::new("index", &[]), &index_url, None).await?;
    let index_sha256 = index_report.response_sha256.clone();
    let pages = select_pages(&html_links(&index_bytes, &index_url));
    let mut reports = Vec::with_capacity(pages.len().saturating_add(1));
    reports.push(index_report);
    for (kind, url) in pages {
        let report = fetch_page(&client, kind, &url, Some((&index_url, &index_sha256)))
            .await?
            .0;
        reports.push(report);
    }
    Ok(reports)
}

async fn fetch_page(
    client: &reqwest::Client,
    kind: PageKind,
    url: &Url,
    discovery: Option<(&Url, &str)>,
) -> Result<(LiveProbeReport, Vec<u8>), SubqProbeError> {
    if !allowed_url(url) {
        return Err(SubqProbeError::Transport);
    }
    let response = client
        .get(url.clone())
        .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml")
        .send()
        .await
        .map_err(|_| SubqProbeError::Transport)?;
    let status = response.status().as_u16();
    let request_id = response
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let bytes = collect(response).await?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let request = serde_json::json!({"method":"GET","url":url.as_str(),"authenticated":false});
    let request_bytes = serde_json::to_vec(&request).map_err(|_| SubqProbeError::InvalidJson)?;
    let response_sha256 = format!("{:x}", Sha256::digest(&bytes));
    let request_sha256 = format!("{:x}", Sha256::digest(&request_bytes));
    let checks = if status == 200 && !bytes.is_empty() {
        vec![
            "official_docs_host".to_owned(),
            "nonempty_document".to_owned(),
        ]
    } else {
        Vec::new()
    };
    let classification = if checks.len() == 2 {
        "observed_expected_contract"
    } else if (200..300).contains(&status) {
        "observed_unexpected_contract"
    } else if (300..400).contains(&status) {
        "redirect_not_followed"
    } else if status >= 500 {
        "provider_failure_indeterminate"
    } else {
        "documentation_http_error"
    };
    let native_response = match discovery {
        Some((source_url, source_sha256)) => serde_json::json!({
            "source_url":url.as_str(),
            "content_type":content_type,
            "body_utf8":text,
            "discovery_source_url":source_url.as_str(),
            "discovery_source_sha256":source_sha256
        }),
        None => serde_json::json!({
            "source_url":url.as_str(),
            "content_type":content_type,
            "body_utf8":text
        }),
    };
    let path = if url.path() == "/" {
        "index"
    } else {
        url.path().trim_start_matches('/')
    };
    let report = LiveProbeReport {
        probe_id: format!("subq/docs/{}", kind.id),
        expected_assertions: vec![
            "official_docs_host".to_owned(),
            "nonempty_document".to_owned(),
        ],
        endpoint: url.path().to_owned(),
        model_id: None,
        wire: "subq.docs".to_owned(),
        status,
        classification: classification.to_owned(),
        response_sha256,
        request_sha256,
        request,
        response: native_response,
        request_evidence_base64: base64::engine::general_purpose::STANDARD.encode(request_bytes),
        response_evidence_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
        scope: format!("subq.ai/docs/{}/{}", kind.id, path),
        observed_at: jiff::Timestamp::now().to_string(),
        checks,
        request_id,
        resource_cleanup: None,
    };
    Ok((report, bytes))
}

fn select_pages(urls: &[Url]) -> Vec<(PageKind, Url)> {
    let mut selected = Vec::new();
    for kind in PAGE_KINDS {
        if let Some(url) = urls.iter().find(|url| {
            let target =
                format!("{} {}", url.path(), url.query().unwrap_or_default()).to_ascii_lowercase();
            allowed_url(url) && kind.matches.iter().any(|needle| target.contains(needle))
        }) {
            selected.push((kind, url.clone()));
        }
    }
    selected
}

fn html_links(bytes: &[u8], base: &Url) -> Vec<Url> {
    let html = String::from_utf8_lossy(bytes);
    let lower = html.to_ascii_lowercase();
    let raw = html.as_bytes();
    let mut urls = Vec::new();
    let mut offset = 0_usize;
    let mut parsed = 0_usize;
    while parsed < LINK_LIMIT {
        let Some((relative, _)) = lower
            .get(offset..)
            .and_then(|tail| tail.match_indices("href").next())
        else {
            break;
        };
        let Some(start) = offset.checked_add(relative) else {
            break;
        };
        let before = start.checked_sub(1).and_then(|at| raw.get(at)).copied();
        let mut cursor = start.saturating_add(4);
        while raw.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor = cursor.saturating_add(1);
        }
        if !(before.is_none_or(|byte| byte.is_ascii_whitespace() || byte == b'<'))
            || raw.get(cursor) != Some(&b'=')
        {
            offset = cursor.saturating_add(1);
            continue;
        }
        cursor = cursor.saturating_add(1);
        while raw.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor = cursor.saturating_add(1);
        }
        let quote = raw
            .get(cursor)
            .copied()
            .filter(|byte| *byte == b'\'' || *byte == b'"');
        if quote.is_some() {
            cursor = cursor.saturating_add(1);
        }
        let value_start = cursor;
        while let Some(byte) = raw.get(cursor) {
            if quote.is_some_and(|mark| *byte == mark)
                || (quote.is_none() && (byte.is_ascii_whitespace() || *byte == b'>'))
            {
                break;
            }
            cursor = cursor.saturating_add(1);
        }
        parsed = parsed.saturating_add(1);
        if cursor.saturating_sub(value_start) <= HREF_LIMIT {
            if let Some(value) = html.get(value_start..cursor) {
                if let Ok(mut url) = base.join(&value.replace("&amp;", "&")) {
                    url.set_fragment(None);
                    if allowed_url(&url) {
                        urls.push(url);
                    }
                }
            }
        }
        offset = cursor.saturating_add(1);
    }
    urls
}

fn allowed_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("docs.subq.ai")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
}

async fn collect(response: reqwest::Response) -> Result<Vec<u8>, SubqProbeError> {
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| SubqProbeError::Transport)?;
        if bytes
            .len()
            .checked_add(chunk.len())
            .is_none_or(|size| size > BODY_LIMIT)
        {
            return Err(SubqProbeError::ResponseTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{allowed_url, html_links, select_pages};
    use url::Url;

    #[test]
    fn homepage_discovers_bounded_official_pages() -> Result<(), Box<dyn std::error::Error>> {
        let html = br#"<a href="/endpoints/chat-completions/">Chat</a><a href='/endpoints/responses/'>Responses</a><a href="/endpoints/systemone/">SystemOne</a><a href="/endpoints/files-api/">Files</a><a href="/guides/authentication/">Auth</a><a href="/guides/structured-output/">Structured Output</a><a href="https://evil.example/endpoints/chat-completions/">evil</a><a href="http://docs.subq.ai/endpoints/files-api/">plain</a><a data-href="/chat/">not a link</a>"#;
        let base = Url::parse("https://docs.subq.ai/")?;
        let pages = select_pages(&html_links(html, &base));
        assert_eq!(pages.len(), 6);
        assert_eq!(
            pages
                .iter()
                .map(|(kind, _)| kind.id)
                .collect::<Vec<_>>()
                .join(","),
            "chat,responses,systemone,files,auth,structured-output"
        );
        for input in [
            "https://docs.subq.ai.evil.example/chat",
            "https://user@docs.subq.ai/chat",
            "http://docs.subq.ai/chat",
            "https://docs.subq.ai:8443/chat",
        ] {
            assert!(!allowed_url(&Url::parse(input)?));
        }
        let unmatched = select_pages(&[]);
        assert!(unmatched.is_empty());
        assert_eq!(html_links(&vec![b'a'; 2_049], &base), Vec::<Url>::new());
        let many_links = "<a href='/chat/'>".repeat(520);
        assert_eq!(html_links(many_links.as_bytes(), &base).len(), 512);
        Ok(())
    }
}
