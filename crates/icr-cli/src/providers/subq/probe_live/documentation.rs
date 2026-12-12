//! Bounded retrieval of relevant official `SubQ` documentation pages.

use super::{LiveProbeReport, SubqProbeError};
use base64::Engine as _;
use futures_util::StreamExt;
use sha2::{Digest as _, Sha256};
use std::time::Duration;
use url::Url;

const SITEMAP: &str = "https://docs.subq.ai/sitemap.xml";
const BODY_LIMIT: usize = 1_048_576;
const PAGE_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Copy)]
struct PageKind {
    id: &'static str,
    matches: &'static [&'static str],
}

const PAGE_KINDS: [PageKind; 6] = [
    PageKind {
        id: "chat",
        matches: &["chat-completions", "/chat/", "/chat."],
    },
    PageKind {
        id: "responses",
        matches: &["responses"],
    },
    PageKind {
        id: "systemone",
        matches: &["systemone", "system-one"],
    },
    PageKind {
        id: "files",
        matches: &["files-api", "/files/", "/files."],
    },
    PageKind {
        id: "auth",
        matches: &["authentication", "api-keys", "/auth/", "/auth."],
    },
    PageKind {
        id: "structured-output",
        matches: &["structured-output", "json-schema", "response-format"],
    },
];

/// Fetches the official sitemap and at most one matching page for each target
/// surface. Requests carry no credential and never follow redirects.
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
    let sitemap_bytes = fetch_bytes(&client, SITEMAP).await?;
    if sitemap_bytes.is_empty() {
        return Err(SubqProbeError::InvalidJson);
    }
    let sitemap_sha256 = format!("{:x}", Sha256::digest(&sitemap_bytes));
    let request = serde_json::json!({"method":"GET","url":SITEMAP,"authenticated":false});
    let request_bytes = serde_json::to_vec(&request).map_err(|_| SubqProbeError::InvalidJson)?;
    let sitemap_text = String::from_utf8_lossy(&sitemap_bytes).into_owned();
    let sitemap_report = LiveProbeReport {
        probe_id: "subq/docs/sitemap".to_owned(),
        expected_assertions: vec![
            "official_docs_host".to_owned(),
            "nonempty_document".to_owned(),
        ],
        endpoint: "/sitemap.xml".to_owned(),
        model_id: None,
        wire: "subq.docs".to_owned(),
        status: 200,
        classification: "observed_expected_contract".to_owned(),
        response_sha256: sitemap_sha256.clone(),
        request_sha256: format!("{:x}", Sha256::digest(&request_bytes)),
        request_evidence_base64: base64::engine::general_purpose::STANDARD.encode(&request_bytes),
        response_evidence_base64: base64::engine::general_purpose::STANDARD.encode(&sitemap_bytes),
        request,
        response: serde_json::json!({"source_url":SITEMAP,"body_utf8":sitemap_text}),
        scope: "subq.ai/docs/sitemap".to_owned(),
        observed_at: jiff::Timestamp::now().to_string(),
        checks: vec![
            "official_docs_host".to_owned(),
            "nonempty_document".to_owned(),
        ],
        request_id: None,
        resource_cleanup: None,
    };
    let urls = sitemap_urls(&sitemap_bytes)?;
    let pages = select_pages(&urls);
    let mut reports = Vec::with_capacity(pages.len().saturating_add(1));
    reports.push(sitemap_report);
    for (kind, url) in pages {
        reports.push(fetch_page(&client, kind, &url, &sitemap_sha256).await?);
    }
    Ok(reports)
}

async fn fetch_page(
    client: &reqwest::Client,
    kind: PageKind,
    url: &Url,
    sitemap_sha256: &str,
) -> Result<LiveProbeReport, SubqProbeError> {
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
    let url_path = url.path().to_owned();
    Ok(LiveProbeReport {
        probe_id: format!("subq/docs/{}", kind.id),
        expected_assertions: vec![
            "official_docs_host".to_owned(),
            "nonempty_document".to_owned(),
        ],
        endpoint: url_path,
        model_id: None,
        wire: "subq.docs".to_owned(),
        status,
        classification: classification.to_owned(),
        response_sha256,
        request_sha256,
        request,
        response: serde_json::json!({
            "source_url":url.as_str(),
            "sitemap_url":SITEMAP,
            "sitemap_sha256":sitemap_sha256,
            "content_type":content_type,
            "body_utf8":text
        }),
        request_evidence_base64: base64::engine::general_purpose::STANDARD.encode(request_bytes),
        response_evidence_base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
        scope: format!(
            "subq.ai/docs/{}/{}",
            kind.id,
            url.path().trim_start_matches('/')
        ),
        observed_at: jiff::Timestamp::now().to_string(),
        checks,
        request_id,
        resource_cleanup: None,
    })
}

fn select_pages(urls: &[Url]) -> Vec<(PageKind, Url)> {
    let mut selected = Vec::new();
    for kind in PAGE_KINDS {
        if let Some(url) = urls.iter().find(|url| {
            let path = url.path().to_ascii_lowercase();
            kind.matches.iter().any(|needle| path.contains(needle))
        }) {
            selected.push((kind, url.clone()));
        }
    }
    selected
}

fn sitemap_urls(bytes: &[u8]) -> Result<Vec<Url>, SubqProbeError> {
    let sitemap = std::str::from_utf8(bytes).map_err(|_| SubqProbeError::Transport)?;
    let mut urls = Vec::new();
    let mut remaining = sitemap;
    while let Some((_, after_open)) = remaining.split_once("<loc>") {
        let Some((location, after_close)) = after_open.split_once("</loc>") else {
            break;
        };
        let location = location.trim().replace("&amp;", "&");
        match Url::parse(&location).or_else(|_| Url::parse(SITEMAP)?.join(&location)) {
            Ok(url) if allowed_url(&url) => urls.push(url),
            Ok(_) | Err(_) => {}
        }
        remaining = after_close;
    }
    Ok(urls)
}

fn allowed_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("docs.subq.ai")
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
}

async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, SubqProbeError> {
    let response = client
        .get(url)
        .header(reqwest::header::ACCEPT, "application/xml,text/xml")
        .send()
        .await
        .map_err(|_| SubqProbeError::Transport)?;
    if response.status().as_u16() != 200 {
        return Err(SubqProbeError::Transport);
    }
    collect(response).await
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
    use super::{allowed_url, select_pages, sitemap_urls};
    use url::Url;

    #[test]
    fn sitemap_keeps_only_relevant_same_host_https_pages() -> Result<(), Box<dyn std::error::Error>>
    {
        let xml = br"<urlset><url><loc>https://docs.subq.ai/endpoints/chat-completions/</loc></url><url><loc>https://docs.subq.ai/endpoints/responses/</loc></url><url><loc>https://docs.subq.ai/endpoints/systemone/</loc></url><url><loc>https://docs.subq.ai/endpoints/files-api/</loc></url><url><loc>https://docs.subq.ai/guides/authentication/</loc></url><url><loc>https://docs.subq.ai/guides/structured-output/</loc></url><url><loc>https://evil.example/endpoints/chat-completions/</loc></url><url><loc>http://docs.subq.ai/endpoints/files-api/</loc></url></urlset>";
        let urls = sitemap_urls(xml)?;
        let pages = select_pages(&urls);
        assert_eq!(pages.len(), 6);
        assert_eq!(pages[0].0.id, "chat");
        assert_eq!(pages[1].0.id, "responses");
        assert_eq!(pages[2].0.id, "systemone");
        assert_eq!(pages[3].0.id, "files");
        assert_eq!(pages[4].0.id, "auth");
        assert_eq!(pages[5].0.id, "structured-output");
        Ok(())
    }

    #[test]
    fn url_filter_rejects_subdomains_credentials_and_non_https()
    -> Result<(), Box<dyn std::error::Error>> {
        for input in [
            "https://docs.subq.ai.evil.example/chat",
            "https://user@docs.subq.ai/chat",
            "http://docs.subq.ai/chat",
            "https://docs.subq.ai:8443/chat",
        ] {
            assert!(!allowed_url(&Url::parse(input)?));
        }
        Ok(())
    }
}
